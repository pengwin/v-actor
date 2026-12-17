//! The real `SlotRegistry` under the loom model checker. The scenarios are small on
//! purpose: loom explores every schedule of them (up to a bound on preemptions), where
//! the shuttle tests sample schedules of a larger race. Run with `just test-loom`.

use std::sync::{Arc as StdArc, PoisonError, atomic::Ordering};

use loom::{
    future::block_on,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU8, AtomicUsize},
    },
    thread,
};
use rstest::{fixture, rstest};
use v_verified_core::lifecycle::InstancePhase;

use super::{
    Activated, Activation, SlotHandle, SlotRegistry,
    loom_backend::LoomBackend,
    loom_primitives::{LoomPause, LoomSignal},
};

const KEY: u8 = 0;
const LIVE: u8 = 0;
const STOPPING: u8 = 1;
const RELEASED: u8 = 2;

/// Every schedule with at most this many preemptions is explored.
const PREEMPTION_BOUND: usize = 2;

type Registry = SlotRegistry<u8, Handle, LoomBackend>;

struct Instance {
    phase: AtomicU8,
    released: LoomSignal,
}

impl Instance {
    fn phase(&self) -> InstancePhase {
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

/// What the test observes about all instances of the key. Shared through a plain `Arc`:
/// only what is inside has to be visible to loom.
#[derive(Default)]
struct Ledger {
    existing: AtomicUsize,
    max_existing: AtomicUsize,
    leaked: AtomicBool,
    instances: Mutex<Vec<Arc<Instance>>>,
}

impl Ledger {
    /// Creates an instance: from here on it exists until it is released.
    fn create(self: &StdArc<Self>) -> Handle {
        let instance = Arc::new(Instance {
            phase: AtomicU8::new(LIVE),
            released: LoomSignal::default(),
        });
        let existing = self.existing.fetch_add(1, Ordering::SeqCst) + 1;
        let _ = self.max_existing.fetch_max(existing, Ordering::SeqCst);
        self.instances
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::clone(&instance));
        Handle {
            instance,
            ledger: StdArc::clone(self),
        }
    }

    /// Stops the instances created so far and lets them finish.
    fn stop_and_finish(&self) {
        let instances = self
            .instances
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        for instance in instances {
            instance.stop();
            // The instance is gone before anyone can see it as released.
            let _ = self.existing.fetch_sub(1, Ordering::SeqCst);
            instance.phase.store(RELEASED, Ordering::SeqCst);
            instance.released.notify_all();
        }
    }
}

struct Handle {
    instance: Arc<Instance>,
    ledger: StdArc<Ledger>,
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
        loop {
            let listener = self.instance.released.listen();
            if self.instance.phase() == InstancePhase::Released {
                return true;
            }
            listener.await;
        }
    }
}

/// One explored execution: the registry, what happened to its instances, and the flag that
/// cancels a caller.
struct Race {
    registry: Arc<Registry>,
    ledger: StdArc<Ledger>,
    cancelled: Arc<AtomicBool>,
    cancel: Arc<LoomSignal>,
}

impl Race {
    fn new() -> Self {
        Self {
            registry: Arc::new(Registry::new()),
            ledger: StdArc::new(Ledger::default()),
            cancelled: Arc::new(AtomicBool::new(false)),
            cancel: Arc::new(LoomSignal::default()),
        }
    }

    /// One call of `get_or_init`. With `attach` the activator hands its instance to the
    /// slot at once; without, it returns the instance at the end. Either can be cancelled
    /// in between.
    fn call(&self, attach: bool) -> impl Future<Output = ()> + Send + use<> {
        let (registry, ledger) = (Arc::clone(&self.registry), StdArc::clone(&self.ledger));
        async move {
            let _ = registry
                .get_or_init(
                    &KEY,
                    |_key, activation: Activation<u8, Handle, LoomBackend>| async move {
                        if attach {
                            let _ = activation.attach(ledger.create());
                            LoomPause::default().await;
                            Ok::<_, ()>(Activated::Attached)
                        } else {
                            // Nothing of the instance exists before the activator finishes,
                            // so a cancelled activator leaves nothing behind.
                            LoomPause::default().await;
                            Ok(Activated::Handle(ledger.create()))
                        }
                    },
                    |_failure| (),
                )
                .await;
        }
    }

    fn caller(&self, attach: bool) -> thread::JoinHandle<()> {
        let call = self.call(attach);
        thread::spawn(move || block_on(call))
    }

    /// A caller whose future is dropped once the race is cancelled, wherever it is.
    fn cancelled_caller(&self, attach: bool) -> thread::JoinHandle<()> {
        let call = self.call(attach);
        let (cancelled, cancel) = (Arc::clone(&self.cancelled), Arc::clone(&self.cancel));
        thread::spawn(move || {
            block_on(futures_lite::future::or(
                async move {
                    loop {
                        let listener = cancel.listen();
                        if cancelled.load(Ordering::SeqCst) {
                            return;
                        }
                        listener.await;
                    }
                },
                call,
            ));
        })
    }

    /// Stops the instance, lets it finish and collects the slot.
    fn collector(&self) -> thread::JoinHandle<()> {
        let (registry, ledger) = (Arc::clone(&self.registry), StdArc::clone(&self.ledger));
        thread::spawn(move || {
            ledger.stop_and_finish();
            drop(registry.remove_if_stopped(&KEY));
        })
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.cancel.notify_all();
    }

    fn finish(self, threads: impl IntoIterator<Item = thread::JoinHandle<()>>) {
        for thread in threads {
            assert!(thread.join().is_ok(), "a thread of the race panicked");
        }
        assert!(
            self.ledger.max_existing.load(Ordering::SeqCst) <= 1,
            "two instances of one key existed at the same time"
        );
        assert!(
            !self.ledger.leaked.load(Ordering::SeqCst),
            "the registry dropped an instance that still exists"
        );
        assert_eq!(
            self.registry.model_violations(),
            0,
            "the registry diverged from its model"
        );
    }
}

/// A model checker that explores every schedule with at most `PREEMPTION_BOUND` preemptions.
#[fixture]
fn bounded() -> loom::model::Builder {
    let mut model = loom::model::Builder::new();
    model.preemption_bound = Some(PREEMPTION_BOUND);
    model
}

#[rstest]
#[case::returns_the_instance(false)]
#[case::attaches_the_instance(true)]
fn loom_two_callers_and_a_collector_never_make_two_instances(
    bounded: loom::model::Builder,
    #[case] attach: bool,
) {
    bounded.check(move || {
        let race = Race::new();
        let threads = [race.caller(attach), race.collector()];
        block_on(race.call(attach));
        race.finish(threads);
    });
}

/// A cancelled activator that attached its instance leaves it to the slot, and the waiter
/// gets it. One that attached nothing leaves nothing, and the waiter is woken to activate
/// the key itself. A waiter that is not woken stays asleep, which loom reports as a deadlock.
#[rstest]
#[case::attached_its_instance(true)]
#[case::attached_nothing(false)]
fn loom_a_cancelled_activator_neither_strands_the_waiter_nor_loses_its_instance(
    bounded: loom::model::Builder,
    #[case] attach: bool,
) {
    bounded.check(move || {
        let race = Race::new();
        let threads = [race.cancelled_caller(attach), race.caller(attach)];
        race.cancel();
        race.finish(threads);
    });
}
