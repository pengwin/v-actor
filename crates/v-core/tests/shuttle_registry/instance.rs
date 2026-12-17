use std::sync::PoisonError;

use shuttle::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering},
};
use v_core::utils::SlotHandle;
use v_verified_core::lifecycle::InstancePhase;

const LIVE: u8 = 0;
const STOPPING: u8 = 1;
const RELEASED: u8 = 2;

/// How many times a caller polls a stopping instance before it gives up, like the shutdown
/// timeout of the real runtime.
const RELEASE_POLLS: usize = 40;

/// What the test observes about all instances of the key.
#[derive(Default)]
pub struct Ledger {
    existing: AtomicUsize,
    max_existing: AtomicUsize,
    leaked: AtomicBool,
    instances: Mutex<Vec<Arc<Instance>>>,
}

impl Ledger {
    /// The most instances that ever existed at the same time.
    pub fn max_existing(&self) -> usize {
        self.max_existing.load(Ordering::SeqCst)
    }

    /// Whether the registry dropped the handle of an instance that still existed.
    pub fn leaked(&self) -> bool {
        self.leaked.load(Ordering::SeqCst)
    }

    fn snapshot(&self) -> Vec<Arc<Instance>> {
        self.instances
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Stops every instance created so far.
    pub fn stop_all(&self) {
        for instance in self.snapshot() {
            instance.stop();
        }
    }

    /// Lets every stopping instance finish.
    pub fn finish_stopping(&self) {
        for instance in self.snapshot() {
            if instance.phase.load(Ordering::SeqCst) == STOPPING {
                // The instance is gone before anyone can see it as released.
                self.existing.fetch_sub(1, Ordering::SeqCst);
                instance.phase.store(RELEASED, Ordering::SeqCst);
            }
        }
    }
}

/// One instance; the reference the registry publishes points at it.
pub struct Instance {
    phase: AtomicU8,
}

impl Instance {
    pub fn phase(&self) -> InstancePhase {
        match self.phase.load(Ordering::SeqCst) {
            LIVE => InstancePhase::Live,
            STOPPING => InstancePhase::Stopping,
            _ => InstancePhase::Released,
        }
    }

    fn stop(&self) {
        let _ = self
            .phase
            .compare_exchange(LIVE, STOPPING, Ordering::SeqCst, Ordering::SeqCst);
    }
}

/// The owned handle the registry keeps for an instance.
pub struct Handle {
    instance: Arc<Instance>,
    ledger: Arc<Ledger>,
}

impl Handle {
    /// Creates an instance: from here on it exists until it is released.
    pub fn create(ledger: &Arc<Ledger>) -> Self {
        let instance = Arc::new(Instance {
            phase: AtomicU8::new(LIVE),
        });
        let existing = ledger.existing.fetch_add(1, Ordering::SeqCst) + 1;
        ledger.max_existing.fetch_max(existing, Ordering::SeqCst);
        ledger
            .instances
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::clone(&instance));
        Self {
            instance,
            ledger: Arc::clone(ledger),
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        if self.instance.phase() != InstancePhase::Released {
            self.ledger.leaked.store(true, Ordering::SeqCst);
        }
    }
}

impl SlotHandle for Handle {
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
        for _ in 0..RELEASE_POLLS {
            if self.instance.phase() == InstancePhase::Released {
                return true;
            }
            shuttle::future::yield_now().await;
        }
        false
    }
}
