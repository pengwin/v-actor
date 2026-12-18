//! The real `LifecycleCell` under the loom model checker: every ordering of its atomic
//! operations and of the wake-ups of `event_listener` is explored, with the memory orderings
//! the cell asks for. Run with `just test-loom`.

use std::sync::Weak;

use loom::{future::block_on, sync::Arc, thread};
use rstest::{fixture, rstest};
use v_verified_core::lifecycle::{LifecycleEvent, LifecycleFlags};

use crate::utils::{CancellationHandle, OnCancel};

use super::lifecycle_cell::LifecycleCell;

const PREEMPTION_BOUND: usize = 2;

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
        let cell = Arc::new(LifecycleCell::new());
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
        let cell = Arc::new(LifecycleCell::new());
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

/// A runtime cancelled while an actor is being created stops that actor, whichever comes
/// first: the cell subscribes before the handle takes its subscribers, or finds them taken and
/// stops itself. Its mailbox wait then ends on the one event of the cell.
#[rstest]
fn loom_a_cancelled_runtime_stops_a_new_actor(bounded: loom::model::Builder) {
    bounded.check(|| {
        let handle = Arc::new(CancellationHandle::default());
        let token = handle.cancellation_token();
        let canceller = thread::spawn({
            let handle = Arc::clone(&handle);
            move || handle.cancel()
        });

        let cell = std::sync::Arc::new(LifecycleCell::new());
        token.subscribe(
            std::sync::Arc::downgrade(&cell) as Weak<LifecycleCell> as Weak<dyn OnCancel>
        );
        let flags = block_on(cell.wait_closed());

        assert!(flags.intersects(LifecycleFlags::STOPPED));
        assert!(canceller.join().is_ok());
    });
}
