use rstest::{fixture, rstest};

use super::{
    ActorObservation, GcAction, GcPassSchedule, TrackedActor, evaluate_gc_actor, evaluate_gc_pass,
};

#[fixture]
fn tracker() -> TrackedActor {
    TrackedActor {
        sent_counter: 1,
        processed_counter: 1,
        last_activity_ms: 100,
    }
}

#[fixture]
fn one_more_sent() -> ActorObservation {
    ActorObservation {
        is_terminal: false,
        has_stats: true,
        sent_messages: 2,
        processed_messages: 1,
    }
}

#[fixture]
fn terminal_without_stats() -> ActorObservation {
    ActorObservation {
        is_terminal: true,
        has_stats: false,
        sent_messages: 0,
        processed_messages: 0,
    }
}

#[rstest]
#[case(0, true, GcPassSchedule::StopCollection)]
#[case(0, false, GcPassSchedule::StopCollection)]
#[case(3, true, GcPassSchedule::ScheduleNextTick)]
#[case(3, false, GcPassSchedule::RunOnce)]
fn test_gc_pass_schedule(
    #[case] tracked_count: usize,
    #[case] start_gc: bool,
    #[case] expected: GcPassSchedule,
) {
    assert_eq!(evaluate_gc_pass(tracked_count, start_gc), expected);
}

#[rstest]
fn test_activity_resets_idle_timer_then_idle_shuts_down(
    tracker: TrackedActor,
    one_more_sent: ActorObservation,
) {
    let active = evaluate_gc_actor(tracker, one_more_sent, 500, 50);
    assert_eq!(active.action, GcAction::KeepActive);
    assert_eq!(active.tracker.last_activity_ms, 500);

    let idle = evaluate_gc_actor(active.tracker, one_more_sent, 550, 50);

    assert_eq!(idle.action, GcAction::GracefulShutdown);
}

#[rstest]
fn test_terminal_or_missing_stats_triggers_removal(
    tracker: TrackedActor,
    terminal_without_stats: ActorObservation,
) {
    let step = evaluate_gc_actor(tracker, terminal_without_stats, 600, 50);

    assert_eq!(step.action, GcAction::Remove);
}
