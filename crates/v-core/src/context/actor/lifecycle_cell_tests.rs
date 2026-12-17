//! The real `LifecycleCell` under the loom model checker: every ordering of its atomic
//! operations and wake-ups is explored, with the memory orderings the cell asks for.

use std::sync::atomic::Ordering;

use loom::{
    future::block_on,
    sync::{Arc, atomic::AtomicU8},
    thread,
};
use rstest::{fixture, rstest};
use v_verified_core::lifecycle::{LifecycleEvent, LifecycleFlags};

use crate::utils::{LoomListener, LoomSignal};

use super::lifecycle_cell::{CellPrimitives, ChangeSignal, FlagBits, LifecycleCell};

struct LoomPrimitives;

impl CellPrimitives for LoomPrimitives {
    type Bits = AtomicU8;
    type Signal = LoomSignal;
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

impl ChangeSignal for LoomSignal {
    type Listener = LoomListener;

    fn new() -> Self {
        Self::default()
    }

    fn listen(&self) -> Self::Listener {
        Self::listen(self)
    }

    fn notify_all(&self) {
        Self::notify_all(self);
    }
}

type Cell = LifecycleCell<LoomPrimitives>;

const PREEMPTION_BOUND: usize = 3;

/// A model checker that explores every schedule with at most `PREEMPTION_BOUND` preemptions.
#[fixture]
fn bounded() -> loom::model::Builder {
    let mut model = loom::model::Builder::new();
    model.preemption_bound = Some(PREEMPTION_BOUND);
    model
}

/// A waiter never misses the flag it waits for, wherever the event lands between its two
/// looks at the flags and its going to sleep. A missed wake-up would leave it asleep, which
/// loom reports as a deadlock.
#[rstest]
#[case::start(LifecycleEvent::Start, LifecycleFlags::STARTED, true)]
#[case::context_dropped(LifecycleEvent::DropContext, LifecycleFlags::STARTED, false)]
#[case::finish(LifecycleEvent::Finish, LifecycleFlags::FINISHED, true)]
fn loom_a_waiter_never_misses_the_event(
    #[case] event: LifecycleEvent,
    #[case] target: LifecycleFlags,
    #[case] expected: bool,
) {
    loom::model(move || {
        let cell = Arc::new(Cell::new());
        let writer = thread::spawn({
            let cell = Arc::clone(&cell);
            move || cell.apply(event)
        });

        let reached = block_on(cell.wait_for(target, LifecycleFlags::CONTEXT_DROPPED));

        assert_eq!(reached, expected);
        assert!(writer.join().is_ok());
    });
}

/// Two events applied at once are both recorded, and a waiter of each is woken: no flag is
/// lost to a concurrent `fetch_or`.
#[rstest]
fn loom_concurrent_events_are_all_recorded(bounded: loom::model::Builder) {
    bounded.check(|| {
        let cell = Arc::new(Cell::new());
        let stopper = thread::spawn({
            let cell = Arc::clone(&cell);
            move || cell.apply(LifecycleEvent::Stop)
        });
        let finisher = thread::spawn({
            let cell = Arc::clone(&cell);
            move || cell.apply(LifecycleEvent::Finish)
        });

        block_on(cell.wait_released());
        let stopped = block_on(cell.wait_stopped());

        assert!(stopped);
        assert!(stopper.join().is_ok());
        assert!(finisher.join().is_ok());
    });
}
