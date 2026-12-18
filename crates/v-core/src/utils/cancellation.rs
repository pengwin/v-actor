use std::sync::{Arc, PoisonError, Weak, atomic::Ordering};

#[cfg(loom)]
use loom::sync::{Mutex, atomic::AtomicBool};
#[cfg(not(loom))]
use std::sync::{Mutex, atomic::AtomicBool};

use async_channel::{Receiver, Sender, bounded};

/// Something that stops when a [`CancellationHandle`] it subscribed to is cancelled.
///
/// An actor's lifecycle cell subscribes once, when the actor is created. Its waiters then
/// watch one event for both a stop of the actor and a cancellation of the runtime, instead of
/// listening to the runtime token on every send and every receive.
pub trait OnCancel: Send + Sync {
    /// Called once, from the thread that cancels the handle.
    fn on_cancel(&self);
}

/// Subscribers of a handle. Dead entries are dropped whenever the list doubles, so it stays
/// within twice the number of live subscribers.
struct Subscribers {
    /// `None` once the handle is cancelled: later subscribers are cancelled at once.
    entries: Option<Vec<Weak<dyn OnCancel>>>,
    /// Length at which dead entries are dropped next.
    prune_at: usize,
}

const MIN_PRUNE_AT: usize = 64;

impl Subscribers {
    const fn new() -> Self {
        Self {
            entries: Some(Vec::new()),
            prune_at: MIN_PRUNE_AT,
        }
    }

    /// Adds `subscriber`. Returns it back when the handle is already cancelled.
    fn add(&mut self, subscriber: Weak<dyn OnCancel>) -> Option<Weak<dyn OnCancel>> {
        let Some(entries) = &mut self.entries else {
            return Some(subscriber);
        };
        if entries.len() >= self.prune_at {
            entries.retain(|entry| entry.strong_count() > 0);
            self.prune_at = MIN_PRUNE_AT.max(entries.len() * 2);
        }
        entries.push(subscriber);
        None
    }
}

struct Shared {
    is_cancelled: AtomicBool,
    subscribers: Mutex<Subscribers>,
}

impl Shared {
    fn subscribers(&self) -> impl std::ops::DerefMut<Target = Subscribers> + '_ {
        self.subscribers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// Cancellation handle
pub struct CancellationHandle {
    cancel_on_drop: bool,
    shared: Arc<Shared>,
    rx: Receiver<()>,
    tx: Sender<()>,
}

impl Default for CancellationHandle {
    fn default() -> Self {
        let (tx, rx) = bounded(1);
        let shared = Arc::new(Shared {
            is_cancelled: AtomicBool::new(false),
            subscribers: Mutex::new(Subscribers::new()),
        });
        Self {
            shared,
            rx,
            tx,
            cancel_on_drop: true,
        }
    }
}

impl Drop for CancellationHandle {
    fn drop(&mut self) {
        if !self.cancel_on_drop {
            return;
        }
        self.cancel();
    }
}

impl CancellationHandle {
    /// Creates a cancellation handle that does not cancel on drop.
    #[must_use]
    pub fn without_cancel_on_drop() -> Self {
        let mut result = Self::default();
        result.cancel_on_drop = false;
        result
    }

    /// Cancels the token and every subscriber.
    pub fn cancel(&self) {
        if self.shared.is_cancelled.swap(true, Ordering::AcqRel) {
            return;
        }
        let _ = self.tx.force_send(());
        self.tx.close();
        // Taken under the lock that `subscribe` holds while it adds: a subscriber is either in
        // this list or finds the list gone and cancels itself.
        let subscribers = self.shared.subscribers().entries.take();
        for subscriber in subscribers.into_iter().flatten() {
            if let Some(subscriber) = subscriber.upgrade() {
                subscriber.on_cancel();
            }
        }
    }

    /// Is cancelled
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.shared.is_cancelled.load(Ordering::Acquire)
    }

    /// Creates a child cancellation token that will be cancelled when this handle is cancelled.
    #[must_use]
    pub fn cancellation_token(&self) -> CancellationToken {
        CancellationToken {
            shared: Arc::clone(&self.shared),
            rx: self.rx.clone(),
        }
    }
}

/// Cancellation tokens for runtime
pub struct CancellationToken {
    shared: Arc<Shared>,
    rx: Receiver<()>,
}

impl Clone for CancellationToken {
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
            rx: self.rx.clone(),
        }
    }
}

impl CancellationToken {
    /// Returns true if the token has been cancelled.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.shared.is_cancelled.load(Ordering::Acquire)
    }

    /// Returns a cancellation token that will be cancelled when this token is cancelled.
    #[must_use]
    pub async fn wait(&self) -> bool {
        if self.is_cancelled() {
            return true;
        }
        match self.rx.recv().await {
            Ok(()) => true,
            Err(_) => self.is_cancelled(),
        }
    }

    /// Calls [`OnCancel::on_cancel`] of `subscriber` when the token is cancelled, or at once
    /// when it already is. The token holds `subscriber` weakly.
    pub fn subscribe(&self, subscriber: Weak<dyn OnCancel>) {
        let cancelled = self.shared.subscribers().add(subscriber);
        if let Some(subscriber) = cancelled.and_then(|subscriber| subscriber.upgrade()) {
            subscriber.on_cancel();
        }
    }
}
