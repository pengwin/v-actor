//! Deterministic concurrency tests using `shuttle` to verify multi-threaded and
//! multi-task interleavings of `v-core`'s synchronization wrappers around
//! `v-verified-core` Sans-IO state machines.

#![allow(clippy::expect_used, clippy::significant_drop_tightening)]

use std::collections::HashMap;

use rstest::rstest;

use shuttle::sync::{
    Arc, Condvar, Mutex, RwLock,
    atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering},
};
use shuttle::thread;
use v_verified_core::{
    lifecycle::{ActorLifecycleState, LifecycleEvent, LifecycleFlags, SendDecision, check_send},
    registry_slot::{SlotEffect, SlotEvent, SlotMachine},
    round_robin::step_index,
};

/// Shuttle model of `ActorContext::Inner`'s `LifecycleCell` (`AtomicU8` + double-checked wait).
struct ShuttleLifecycleCell {
    bits: AtomicU8,
    lock: Mutex<()>,
    cv: Condvar,
}

impl ShuttleLifecycleCell {
    fn new() -> Self {
        Self {
            bits: AtomicU8::new(LifecycleFlags::new().into()),
            lock: Mutex::new(()),
            cv: Condvar::new(),
        }
    }

    fn load(&self) -> LifecycleFlags {
        self.bits.load(Ordering::Acquire).into()
    }

    fn state(&self) -> ActorLifecycleState {
        self.load().resolve()
    }

    fn apply(&self, event: LifecycleEvent) {
        let mask = event.mask();
        let prev: LifecycleFlags = self.bits.fetch_or(mask.into(), Ordering::AcqRel).into();
        if !prev.contains(mask) {
            let _guard = self.lock.lock().expect("lock poisoned");
            self.cv.notify_all();
        }
    }

    fn wait_for(&self, target: LifecycleFlags, abort: LifecycleFlags) -> bool {
        let watch = target | abort;
        let current = self.load();
        if current.intersects(watch) {
            return current.intersects(target);
        }
        let mut guard = self.lock.lock().expect("lock poisoned");
        loop {
            let current = self.load();
            if current.intersects(watch) {
                return current.intersects(target);
            }
            guard = self.cv.wait(guard).expect("condvar poisoned");
        }
    }
}

#[rstest]
fn shuttle_lifecycle_bitmask_concurrent_waiters() {
    shuttle::check_random(
        || {
            let cell = Arc::new(ShuttleLifecycleCell::new());

            let c_start = cell.clone();
            let t_start = thread::spawn(move || {
                c_start.apply(LifecycleEvent::Start);
            });

            let c_stop = cell.clone();
            let t_stop = thread::spawn(move || {
                c_stop.apply(LifecycleEvent::GracefulShutdown);
                c_stop.apply(LifecycleEvent::Stop);
                c_stop.apply(LifecycleEvent::DropContext);
            });

            let c_wait_finish = cell.clone();
            let t_wait_finish = thread::spawn(move || {
                let done = c_wait_finish.wait_for(
                    LifecycleFlags::FINISHED
                        | LifecycleFlags::STOPPED
                        | LifecycleFlags::CONTEXT_DROPPED,
                    LifecycleFlags::EMPTY,
                );
                assert!(done, "finish waiter must observe a terminal bit");
                let st = c_wait_finish.state();
                assert!(st.is_terminal());
                assert_ne!(check_send(st), SendDecision::Allow);
            });

            let c_wait_start = cell.clone();
            let t_wait_start = thread::spawn(move || {
                let started =
                    c_wait_start.wait_for(LifecycleFlags::STARTED, LifecycleFlags::CONTEXT_DROPPED);
                let flags = c_wait_start.load();
                if started {
                    assert!(flags.contains(LifecycleFlags::STARTED));
                } else {
                    assert!(flags.contains(LifecycleFlags::CONTEXT_DROPPED));
                }
            });

            t_start.join().expect("start thread panicked");
            t_stop.join().expect("stop thread panicked");
            t_wait_finish.join().expect("finish waiter panicked");
            t_wait_start.join().expect("start waiter panicked");

            assert_eq!(cell.state(), ActorLifecycleState::ContextDropped);
        },
        200,
    );
}

struct ShuttleSlotEntry {
    machine: SlotMachine,
    active_gen: Option<(u64, Arc<AtomicBool>)>,
    waiters: Vec<shuttle::sync::mpsc::Sender<Option<u64>>>,
}

impl ShuttleSlotEntry {
    const fn new() -> Self {
        Self {
            machine: SlotMachine::new(),
            active_gen: None,
            waiters: Vec::new(),
        }
    }
}

struct ShuttleRegistry {
    read_index: RwLock<HashMap<u64, (u64, Arc<AtomicBool>)>>,
    coordinator: Mutex<HashMap<u64, ShuttleSlotEntry>>,
    activations: AtomicUsize,
}

impl ShuttleRegistry {
    fn new() -> Self {
        Self {
            read_index: RwLock::new(HashMap::new()),
            coordinator: Mutex::new(HashMap::new()),
            activations: AtomicUsize::new(0),
        }
    }

    fn get_or_init(&self, id: u64) -> u64 {
        // Lock-free / read-lock fast path
        {
            let index = self.read_index.read().expect("read_index poisoned");
            if let Some((generation, terminal)) = index.get(&id)
                && !terminal.load(Ordering::Acquire)
            {
                return *generation;
            }
        }

        loop {
            enum Action {
                Return(u64),
                Wait(shuttle::sync::mpsc::Receiver<Option<u64>>),
                Start(u64),
            }

            let action = {
                let mut coord = self.coordinator.lock().expect("coordinator poisoned");
                let entry = coord.entry(id).or_insert_with(ShuttleSlotEntry::new);
                let active_is_terminal = entry
                    .active_gen
                    .as_ref()
                    .is_none_or(|(_, term)| term.load(Ordering::Acquire));

                let step = entry
                    .machine
                    .step(SlotEvent::Request { active_is_terminal });
                entry.machine = step.machine;
                match step.effect {
                    SlotEffect::ReturnActive { generation } => Action::Return(generation),
                    SlotEffect::EnqueueWaiter { .. } => {
                        let (tx, rx) = shuttle::sync::mpsc::channel();
                        entry.waiters.push(tx);
                        Action::Wait(rx)
                    }
                    SlotEffect::StartActivation { generation } => {
                        entry.active_gen = None;
                        self.read_index
                            .write()
                            .expect("read_index poisoned")
                            .remove(&id);
                        Action::Start(generation)
                    }
                    _ => unreachable!(
                        "Request only emits ReturnActive/EnqueueWaiter/StartActivation"
                    ),
                }
            };

            match action {
                Action::Return(generation) => return generation,
                Action::Wait(rx) => {
                    if let Ok(Some(generation)) = rx.recv() {
                        return generation;
                    }
                }
                Action::Start(generation) => {
                    // Simulate work outside coordinator lock so GC/other callers interleave here!
                    self.activations.fetch_add(1, Ordering::SeqCst);
                    thread::yield_now();
                    let term = Arc::new(AtomicBool::new(false));

                    let mut coord = self.coordinator.lock().expect("coordinator poisoned");
                    if let Some(entry) = coord.get_mut(&id) {
                        let step = entry
                            .machine
                            .step(SlotEvent::ActivationSucceeded { generation });
                        entry.machine = step.machine;
                        if matches!(step.effect, SlotEffect::PublishAndWake { .. }) {
                            entry.active_gen = Some((generation, term.clone()));
                            self.read_index
                                .write()
                                .expect("read_index poisoned")
                                .insert(id, (generation, term));
                            for w in entry.waiters.drain(..) {
                                let _ = w.send(Some(generation));
                            }
                        }
                    }
                    return generation;
                }
            }
        }
    }

    fn remove_if_stopped(&self, id: u64) -> bool {
        let mut coord = self.coordinator.lock().expect("coordinator poisoned");
        let Some(entry) = coord.get_mut(&id) else {
            return false;
        };
        let active_is_terminal = entry
            .active_gen
            .as_ref()
            .is_none_or(|(_, term)| term.load(Ordering::Acquire));

        let step = entry
            .machine
            .step(SlotEvent::RemoveIfStopped { active_is_terminal });
        entry.machine = step.machine;
        if matches!(step.effect, SlotEffect::RemoveFromIndex { .. }) {
            entry.active_gen = None;
            self.read_index
                .write()
                .expect("read_index poisoned")
                .remove(&id);
            coord.remove(&id);
            return true;
        }
        false
    }

    fn mark_terminal(&self, id: u64) {
        if let Some((_, term)) = self
            .read_index
            .read()
            .expect("read_index poisoned")
            .get(&id)
        {
            term.store(true, Ordering::Release);
        }
    }
}

#[rstest]
fn shuttle_registry_slot_single_flight_and_gc_race() {
    shuttle::check_pct(
        || {
            let reg = Arc::new(ShuttleRegistry::new());
            let mut handles = Vec::new();

            // 3 concurrent callers activating the same actor ID
            for _ in 0..3 {
                let r = reg.clone();
                handles.push(thread::spawn(move || r.get_or_init(42)));
            }

            // 1 concurrent GC thread trying to remove while activation is in flight
            let r_gc = reg.clone();
            let gc_handle = thread::spawn(move || r_gc.remove_if_stopped(42));

            let gens: Vec<u64> = handles
                .into_iter()
                .map(|h| h.join().expect("caller panicked"))
                .collect();
            let removed = gc_handle.join().expect("gc panicked");

            // Single-flight invariant: exactly ONE activation, all callers see gen 0, GC never evicted it
            assert_eq!(reg.activations.load(Ordering::SeqCst), 1);
            assert_eq!(gens, vec![0, 0, 0]);
            assert!(!removed);

            // In-place reactivation when terminal advances generation to 1
            reg.mark_terminal(42);
            assert_eq!(reg.get_or_init(42), 1);
            assert_eq!(reg.activations.load(Ordering::SeqCst), 2);

            // Once terminal again, GC removes the slot and next caller cleanly reactivates
            reg.mark_terminal(42);
            assert!(reg.remove_if_stopped(42));
            let _ = reg.get_or_init(42);
            assert_eq!(reg.activations.load(Ordering::SeqCst), 3);
        },
        300,
        3,
    );
}

#[rstest]
fn shuttle_round_robin_atomic_fetch_update() {
    shuttle::check_random(
        || {
            let cursor = Arc::new(AtomicUsize::new(0));
            let count = 3usize;
            let mut handles = Vec::new();

            for _ in 0..4 {
                let c = cursor.clone();
                handles.push(thread::spawn(move || {
                    let mut picked = Vec::new();
                    for _ in 0..4 {
                        let idx = c
                            .fetch_update(Ordering::Acquire, Ordering::Relaxed, |v| {
                                step_index(v, count)
                            })
                            .expect("count > 0 must succeed");
                        assert!(idx < count);
                        picked.push(idx);
                    }
                    picked
                }));
            }

            let mut freq = [0usize; 3];
            for h in handles {
                for idx in h.join().expect("rr thread panicked") {
                    freq[idx] += 1;
                }
            }
            assert_eq!(freq.iter().sum::<usize>(), 16);
            // 16 picks across 3 slots => counts must be [6, 5, 5] in some order (specifically 0 gets 6)
            assert_eq!(freq, [6, 5, 5]);
        },
        200,
    );
}
