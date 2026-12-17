use std::sync::atomic::Ordering;

#[cfg(loom)]
use loom::sync::atomic::AtomicU8;
#[cfg(not(loom))]
use std::sync::atomic::AtomicU8;

use event_listener::Event;
use v_verified_core::lifecycle::{LifecycleEvent, LifecycleFlags};

use super::life_cycle_state::ActorLifecycleState;

/// Atomic lifecycle bitmask cell with race-free async waiters.
///
/// Built with `--cfg loom` the flags are a loom atomic and `event_listener` runs on loom
/// primitives too, so the model checker explores this very code.
pub struct LifecycleCell {
    flags: AtomicU8,
    changed: Event,
}

impl LifecycleCell {
    pub fn new() -> Self {
        Self {
            flags: AtomicU8::new(LifecycleFlags::new().into()),
            changed: Event::new(),
        }
    }

    fn load(&self) -> LifecycleFlags {
        self.flags.load(Ordering::Acquire).into()
    }

    pub fn state(&self) -> ActorLifecycleState {
        self.load().resolve()
    }

    pub fn apply(&self, event: LifecycleEvent) {
        let mask = event.mask();
        let prev: LifecycleFlags = self.flags.fetch_or(mask.into(), Ordering::AcqRel).into();
        if !prev.contains(mask) {
            self.changed.notify(usize::MAX);
        }
    }

    /// Waits until any flag in `target | abort` is set.
    /// Returns `true` if any flag in `target` is set, `false` otherwise.
    pub async fn wait_for(&self, target: LifecycleFlags, abort: LifecycleFlags) -> bool {
        let watch = target | abort;
        loop {
            let current = self.load();
            if current.intersects(watch) {
                return current.intersects(target);
            }
            // Listen first, then look again: a flag set between the first look and the
            // listener would otherwise be missed, and the waiter would sleep forever.
            let listener = self.changed.listen();
            let current = self.load();
            if current.intersects(watch) {
                return current.intersects(target);
            }
            listener.await;
        }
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
