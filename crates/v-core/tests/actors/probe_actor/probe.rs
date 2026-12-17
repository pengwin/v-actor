use std::sync::atomic::{AtomicUsize, Ordering};

use tokio::sync::Notify;

/// Counts the instances of the probe actor and lets a test hold one of them in place.
#[derive(Default)]
pub struct Probe {
    /// Calls of the factory.
    pub factory_calls: AtomicUsize,
    /// Actor values created so far.
    pub constructed: AtomicUsize,
    /// Actor values that exist right now.
    pub live: AtomicUsize,
    /// The most actor values that ever existed at the same time.
    pub max_live: AtomicUsize,
    /// Signalled when the factory was called.
    pub creating: Notify,
    /// The factory waits for it when the probe is `slow_factory`.
    pub create_gate: Notify,
    /// Signalled when a handler started to hold its instance.
    pub holding: Notify,
    /// A holding handler waits for it.
    pub hold_gate: Notify,
}

impl Probe {
    pub fn on_constructed(&self) -> usize {
        let live = self.live.fetch_add(1, Ordering::SeqCst) + 1;
        self.max_live.fetch_max(live, Ordering::SeqCst);
        self.constructed.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn on_dropped(&self) {
        self.live.fetch_sub(1, Ordering::SeqCst);
    }

    pub fn constructed(&self) -> usize {
        self.constructed.load(Ordering::SeqCst)
    }

    pub fn factory_calls(&self) -> usize {
        self.factory_calls.load(Ordering::SeqCst)
    }

    pub fn live(&self) -> usize {
        self.live.load(Ordering::SeqCst)
    }

    pub fn max_live(&self) -> usize {
        self.max_live.load(Ordering::SeqCst)
    }
}
