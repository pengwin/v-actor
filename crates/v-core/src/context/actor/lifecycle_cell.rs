use std::sync::atomic::{AtomicU8, Ordering};

use event_listener::{Event, EventListener};
use v_verified_core::lifecycle::{LifecycleEvent, LifecycleFlags};

use super::life_cycle_state::ActorLifecycleState;

/// The atomic byte that stores the lifecycle flags.
pub trait FlagBits {
    /// Creates the cell with `bits`.
    fn new(bits: u8) -> Self;

    /// Reads the bits.
    fn load(&self, ordering: Ordering) -> u8;

    /// Sets the bits of `mask` and returns the previous value.
    fn fetch_or(&self, mask: u8, ordering: Ordering) -> u8;
}

/// Wakes the tasks that wait for the flags to change.
pub trait ChangeSignal {
    /// Completes after the next [`ChangeSignal::notify_all`] that follows its creation.
    type Listener: Future<Output = ()> + Send;

    /// Creates a signal nobody listens to.
    fn new() -> Self;

    /// Starts listening.
    fn listen(&self) -> Self::Listener;

    /// Wakes every listener.
    fn notify_all(&self);
}

/// The primitives a [`LifecycleCell`] is built on. Production uses [`StdPrimitives`]; tests
/// substitute primitives a model checker controls and run the same cell code.
pub trait CellPrimitives {
    /// Storage of the flags.
    type Bits: FlagBits;
    /// Wake-up of the waiters.
    type Signal: ChangeSignal;
}

/// `AtomicU8` for the flags and `event_listener::Event` for the waiters.
pub struct StdPrimitives;

impl CellPrimitives for StdPrimitives {
    type Bits = AtomicU8;
    type Signal = Event;
}

impl FlagBits for AtomicU8 {
    fn new(bits: u8) -> Self {
        Self::new(bits)
    }

    fn load(&self, ordering: Ordering) -> u8 {
        self.load(ordering)
    }

    fn fetch_or(&self, mask: u8, ordering: Ordering) -> u8 {
        self.fetch_or(mask, ordering)
    }
}

impl ChangeSignal for Event {
    type Listener = EventListener;

    fn new() -> Self {
        Self::new()
    }

    fn listen(&self) -> Self::Listener {
        self.listen()
    }

    fn notify_all(&self) {
        let _ = self.notify(usize::MAX);
    }
}

/// Atomic lifecycle bitmask cell with race-free async waiters.
pub struct LifecycleCell<P: CellPrimitives = StdPrimitives> {
    flags: P::Bits,
    changed: P::Signal,
}

impl<P: CellPrimitives> LifecycleCell<P> {
    pub fn new() -> Self {
        Self {
            flags: P::Bits::new(LifecycleFlags::new().into()),
            changed: P::Signal::new(),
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
            self.changed.notify_all();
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
