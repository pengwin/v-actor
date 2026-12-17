//! Deterministic concurrency tests using `shuttle` to verify multi-threaded interleavings of
//! the atomic round-robin cursor around the `v-verified-core` step function.
//!
//! The slot registry is tested on its real code in `shuttle_registry_tests` and, like the
//! lifecycle cell, under loom next to its source.

#![allow(clippy::expect_used)]

use rstest::rstest;

use shuttle::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use shuttle::thread;
use v_verified_core::round_robin::step_index;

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
