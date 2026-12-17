use shuttle::{
    future::{block_on, yield_now},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};
use v_core::utils::{Activated, Activation, SlotRegistry};

use super::{
    backend::ShuttleBackend,
    instance::{Handle, Ledger},
};

type Registry = SlotRegistry<u8, Handle, ShuttleBackend>;

const KEY: u8 = 0;

/// What the activators of a race do with the instance they create.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activator {
    /// Returns the instance when the activation is complete.
    Returns,
    /// Hands the instance to the slot at once, then completes.
    Attaches,
    /// Hands the instance to the slot, then fails.
    AttachesThenFails,
}

/// One schedule of callers, a cancelled caller, a stopping instance and garbage collection,
/// all racing for one key of the real registry.
pub struct Race {
    registry: Arc<Registry>,
    ledger: Arc<Ledger>,
    activator: Activator,
}

impl Race {
    pub fn new(activator: Activator) -> Self {
        Self {
            registry: Arc::new(Registry::new()),
            ledger: Arc::new(Ledger::default()),
            activator,
        }
    }

    /// One call of `get_or_init`, owning everything it needs.
    fn call(&self) -> impl Future<Output = ()> + use<> {
        let (registry, ledger, activator) = (
            Arc::clone(&self.registry),
            Arc::clone(&self.ledger),
            self.activator,
        );
        async move {
            let _ = registry
                .get_or_init(
                    &KEY,
                    |_key, activation: Activation<u8, Handle, ShuttleBackend>| async move {
                        match activator {
                            Activator::Returns => {
                                // Nothing of the instance exists before the activator finishes,
                                // so a cancelled activator leaves nothing behind.
                                yield_now().await;
                                Ok(Activated::Handle(Handle::create(&ledger)))
                            }
                            Activator::Attaches => {
                                let _ = activation.attach(Handle::create(&ledger));
                                yield_now().await;
                                Ok(Activated::Attached)
                            }
                            Activator::AttachesThenFails => {
                                let _ = activation.attach(Handle::create(&ledger));
                                yield_now().await;
                                Err(())
                            }
                        }
                    },
                    |_failure| (),
                )
                .await;
        }
    }

    fn caller(&self) -> thread::JoinHandle<()> {
        let call = self.call();
        thread::spawn(move || block_on(call))
    }

    /// A caller whose future is dropped as soon as `cancelled` is set, wherever it is.
    fn cancelled_caller(&self, cancelled: &Arc<AtomicBool>) -> thread::JoinHandle<()> {
        let call = self.call();
        let cancelled = Arc::clone(cancelled);
        thread::spawn(move || {
            block_on(futures_lite::future::or(
                async move {
                    while !cancelled.load(Ordering::SeqCst) {
                        yield_now().await;
                    }
                },
                call,
            ));
        })
    }

    /// Stops the instances, lets them finish and collects the slot, twice.
    fn lifecycle(&self) -> thread::JoinHandle<()> {
        let (registry, ledger) = (Arc::clone(&self.registry), Arc::clone(&self.ledger));
        thread::spawn(move || {
            for _ in 0..2 {
                ledger.stop_all();
                thread::yield_now();
                ledger.finish_stopping();
                drop(registry.remove_if_stopped(&KEY));
            }
        })
    }

    /// Runs the race under the current shuttle schedule and checks what it left behind.
    ///
    /// # Panics
    ///
    /// Panics when two instances of the key existed at once, when the registry dropped an
    /// instance that still existed, or when a step of the registry broke its model.
    pub fn run(self) {
        let cancelled = Arc::new(AtomicBool::new(false));
        let threads = [
            self.caller(),
            self.caller(),
            self.cancelled_caller(&cancelled),
            self.lifecycle(),
        ];
        cancelled.store(true, Ordering::SeqCst);
        for thread in threads {
            assert!(thread.join().is_ok(), "a thread of the race panicked");
        }

        assert!(
            self.ledger.max_existing() <= 1,
            "two instances of one key existed at the same time"
        );
        assert!(
            !self.ledger.leaked(),
            "the registry dropped an instance that still exists"
        );
        assert_eq!(
            self.registry.model_violations(),
            0,
            "the registry diverged from its model"
        );
    }
}
