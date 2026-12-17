//! Deterministic concurrency tests using `shuttle` to verify multi-threaded and
//! multi-task interleavings of `v-core`'s synchronization wrappers around
//! `v-verified-core` Sans-IO state machines.

#![allow(clippy::expect_used, clippy::significant_drop_tightening)]

use rstest::rstest;

use shuttle::sync::{
    Arc, Condvar, Mutex,
    atomic::{AtomicU8, AtomicUsize, Ordering},
};
use shuttle::thread;
use v_verified_core::{
    lifecycle::{ActorLifecycleState, LifecycleEvent, LifecycleFlags, SendDecision, check_send},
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
