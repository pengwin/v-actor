use super::{ActorObservation, GcAction, GcPassSchedule, GcStep, TrackedActor};

/// Decides how to schedule the GC pass based on tracked actor count and `start_gc`.
#[must_use]
pub const fn evaluate_gc_pass(tracked_count: usize, start_gc: bool) -> GcPassSchedule {
    if tracked_count == 0 {
        GcPassSchedule::StopCollection
    } else if start_gc {
        GcPassSchedule::ScheduleNextTick
    } else {
        GcPassSchedule::RunOnce
    }
}

/// Evaluates one tracked actor during a GC pass at monotonic time `now_ms`.
///
/// Panic-free for all inputs, including non-monotonic `now_ms < tracker.last_activity_ms`.
#[must_use]
#[allow(clippy::implicit_saturating_sub)]
pub const fn evaluate_gc_actor(
    tracker: TrackedActor,
    obs: ActorObservation,
    now_ms: u64,
    idle_timeout_ms: u64,
) -> GcStep {
    if obs.is_terminal || !obs.has_stats {
        return GcStep {
            tracker,
            action: GcAction::Remove,
        };
    }

    if obs.sent_messages != tracker.sent_counter
        || obs.processed_messages != tracker.processed_counter
    {
        return GcStep {
            tracker: TrackedActor {
                sent_counter: obs.sent_messages,
                processed_counter: obs.processed_messages,
                last_activity_ms: now_ms,
            },
            action: GcAction::KeepActive,
        };
    }

    let elapsed_ms = if now_ms >= tracker.last_activity_ms {
        now_ms - tracker.last_activity_ms
    } else {
        0
    };

    if elapsed_ms < idle_timeout_ms {
        GcStep {
            tracker,
            action: GcAction::KeepActive,
        }
    } else {
        GcStep {
            tracker,
            action: GcAction::GracefulShutdown,
        }
    }
}
