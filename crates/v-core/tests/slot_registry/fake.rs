use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

use parking_lot::Mutex;
use tokio::sync::Notify;
use v_core::utils::SlotHandle;
use v_verified_core::lifecycle::InstancePhase;

/// What the test observes about all instances of one key.
#[derive(Default)]
pub struct Ledger {
    /// Instances that exist: created and not yet released.
    existing: AtomicUsize,
    /// The most instances that ever existed at the same time.
    max_existing: AtomicUsize,
    /// The registry dropped the handle of an instance that still existed.
    leaked: AtomicBool,
    /// Every instance created so far.
    instances: Mutex<Vec<Arc<Instance>>>,
}

impl Ledger {
    pub fn max_existing(&self) -> usize {
        self.max_existing.load(Ordering::SeqCst)
    }

    pub fn leaked(&self) -> bool {
        self.leaked.load(Ordering::SeqCst)
    }

    /// Stops every live instance, like an actor that calls `stop()`.
    pub fn stop_all(&self) {
        for instance in self.instances.lock().iter() {
            instance.stop();
        }
    }

    /// Lets every stopping instance finish.
    pub fn finish_stopping(&self) {
        for instance in self.instances.lock().iter() {
            let mut phase = instance.phase.lock();
            if *phase == InstancePhase::Stopping {
                *phase = InstancePhase::Released;
                drop(phase);
                self.existing.fetch_sub(1, Ordering::SeqCst);
                instance.released.notify_waiters();
            }
        }
    }
}

/// One scripted instance; the reference the registry publishes points at it.
pub struct Instance {
    phase: Mutex<InstancePhase>,
    released: Notify,
}

impl Instance {
    pub fn phase(&self) -> InstancePhase {
        *self.phase.lock()
    }

    fn stop(&self) {
        let mut phase = self.phase.lock();
        if *phase == InstancePhase::Live {
            *phase = InstancePhase::Stopping;
        }
    }
}

/// The owned handle the registry keeps for an instance.
pub struct FakeHandle {
    instance: Arc<Instance>,
    ledger: Arc<Ledger>,
}

impl FakeHandle {
    /// Creates an instance: from here on it exists until it is released.
    pub fn create(ledger: &Arc<Ledger>) -> Self {
        let instance = Arc::new(Instance {
            phase: Mutex::new(InstancePhase::Live),
            released: Notify::new(),
        });
        let existing = ledger.existing.fetch_add(1, Ordering::SeqCst) + 1;
        ledger.max_existing.fetch_max(existing, Ordering::SeqCst);
        ledger.instances.lock().push(Arc::clone(&instance));
        Self {
            instance,
            ledger: Arc::clone(ledger),
        }
    }
}

impl Drop for FakeHandle {
    fn drop(&mut self) {
        if self.instance.phase() != InstancePhase::Released {
            self.ledger.leaked.store(true, Ordering::SeqCst);
        }
    }
}

impl SlotHandle for FakeHandle {
    type Ref = Arc<Instance>;

    fn to_ref(&self) -> Self::Ref {
        Arc::clone(&self.instance)
    }

    fn phase(&self) -> InstancePhase {
        self.instance.phase()
    }

    fn ref_phase(r: &Self::Ref) -> InstancePhase {
        r.phase()
    }

    fn stop(&self) {
        self.instance.stop();
    }

    async fn released(&self) -> bool {
        loop {
            let notified = self.instance.released.notified();
            if self.instance.phase() == InstancePhase::Released {
                return true;
            }
            notified.await;
        }
    }
}
