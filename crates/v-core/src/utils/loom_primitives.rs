use std::{
    pin::Pin,
    sync::PoisonError,
    task::{Context, Poll, Waker},
};

use loom::sync::{Arc, Mutex};

#[derive(Default)]
struct Waiting {
    /// How many times the signal fired.
    fired: usize,
    wakers: Vec<Waker>,
}

/// A broadcast signal built on loom primitives, so the model checker explores every
/// ordering of listening, notifying and waking.
pub struct LoomSignal {
    waiting: Arc<Mutex<Waiting>>,
}

impl Default for LoomSignal {
    fn default() -> Self {
        Self {
            waiting: Arc::new(Mutex::new(Waiting::default())),
        }
    }
}

impl LoomSignal {
    /// Starts listening: the listener completes after the next `notify_all`.
    #[must_use]
    pub fn listen(&self) -> LoomListener {
        let seen = self
            .waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .fired;
        LoomListener {
            waiting: Arc::clone(&self.waiting),
            seen,
        }
    }

    /// Wakes every listener created so far.
    pub fn notify_all(&self) {
        let wakers = {
            let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
            waiting.fired += 1;
            std::mem::take(&mut waiting.wakers)
        };
        for waker in wakers {
            waker.wake();
        }
    }
}

/// A listener of a [`LoomSignal`].
pub struct LoomListener {
    waiting: Arc<Mutex<Waiting>>,
    seen: usize,
}

impl Future for LoomListener {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let fired = waiting.fired != self.seen;
        if !fired {
            waiting.wakers.push(cx.waker().clone());
        }
        drop(waiting);
        if fired {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }
}

/// Completes on its second poll: one point at which the task that awaits it can be
/// cancelled or overtaken.
#[derive(Default)]
pub struct LoomPause {
    polled: bool,
}

impl Future for LoomPause {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.polled {
            return Poll::Ready(());
        }
        self.polled = true;
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}
