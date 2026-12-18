use std::sync::atomic::Ordering;

#[cfg(loom)]
use loom::sync::atomic::AtomicU8;
#[cfg(not(loom))]
use std::sync::atomic::AtomicU8;

use std::task::Waker;

use atomic_waker::AtomicWaker;
use event_listener::Event;
use v_verified_core::lifecycle::{LifecycleEvent, LifecycleFlags};

use crate::utils::OnCancel;

use super::life_cycle_state::ActorLifecycleState;

/// Atomic lifecycle bitmask cell with race-free async waiters.
///
/// Built with `--cfg loom` the flags are a loom atomic and `event_listener` runs on loom
/// primitives too, so the model checker explores this very code.
pub struct LifecycleCell {
    flags: AtomicU8,
    changed: Event,
    /// The task that receives from the mailbox, woken on every change without a listener of
    /// its own: it waits for the lifecycle after every burst of messages.
    receiver: AtomicWaker,
}

impl LifecycleCell {
    pub fn new() -> Self {
        Self {
            flags: AtomicU8::new(LifecycleFlags::new().into()),
            changed: Event::new(),
            receiver: AtomicWaker::new(),
        }
    }

    fn load(&self) -> LifecycleFlags {
        self.flags.load(Ordering::Acquire).into()
    }

    /// The flags set so far.
    pub fn flags(&self) -> LifecycleFlags {
        self.load()
    }

    /// Registers the task that receives from the mailbox to be woken on the next change.
    /// Look at the flags after registering, or a change made in between is missed.
    pub fn register_receiver(&self, waker: &Waker) {
        self.receiver.register(waker);
    }

    pub fn state(&self) -> ActorLifecycleState {
        self.load().resolve()
    }

    pub fn apply(&self, event: LifecycleEvent) {
        let mask = event.mask();
        let prev: LifecycleFlags = self.flags.fetch_or(mask.into(), Ordering::AcqRel).into();
        if !prev.contains(mask) {
            self.changed.notify(usize::MAX);
            self.receiver.wake();
        }
    }

    /// Waits until any flag in `target | abort` is set.
    /// Returns `true` if any flag in `target` is set, `false` otherwise.
    pub async fn wait_for(&self, target: LifecycleFlags, abort: LifecycleFlags) -> bool {
        self.wait_any(target | abort).await.intersects(target)
    }

    /// Waits until any flag in `watch` is set and returns the flags seen then.
    pub async fn wait_any(&self, watch: LifecycleFlags) -> LifecycleFlags {
        loop {
            let current = self.load();
            if current.intersects(watch) {
                return current;
            }
            // Listen first, then look again: a flag set between the first look and the
            // listener would otherwise be missed, and the waiter would sleep forever.
            let listener = self.changed.listen();
            let current = self.load();
            if current.intersects(watch) {
                return current;
            }
            listener.await;
        }
    }

    /// Waits until the mailbox closes for senders: a stop, a graceful shutdown or the drop
    /// of the context. A cancelled runtime stops the actor, so it ends this wait too. Returns
    /// the flags seen then.
    pub async fn wait_closed(&self) -> LifecycleFlags {
        self.wait_any(
            LifecycleFlags::STOPPED
                | LifecycleFlags::GRACEFUL_STOPPED
                | LifecycleFlags::CONTEXT_DROPPED,
        )
        .await
    }

    pub async fn wait_started(&self) -> bool {
        self.wait_for(LifecycleFlags::STARTED, LifecycleFlags::CONTEXT_DROPPED)
            .await
    }

    pub async fn wait_graceful_stopped(&self) -> bool {
        self.wait_for(
            LifecycleFlags::GRACEFUL_STOPPED,
            LifecycleFlags::CONTEXT_DROPPED,
        )
        .await
    }

    pub async fn wait_stopped(&self) -> bool {
        self.wait_for(LifecycleFlags::STOPPED, LifecycleFlags::CONTEXT_DROPPED)
            .await
    }

    /// Waits until the instance no longer exists: its task finished or its context was
    /// dropped. A requested stop is not enough, the actor may still be handling a message.
    pub async fn wait_released(&self) {
        let _ = self
            .wait_for(
                LifecycleFlags::FINISHED | LifecycleFlags::CONTEXT_DROPPED,
                LifecycleFlags::EMPTY,
            )
            .await;
    }
}

/// A cancelled runtime stops every actor created on it.
impl OnCancel for LifecycleCell {
    fn on_cancel(&self) {
        self.apply(LifecycleEvent::Stop);
    }
}
