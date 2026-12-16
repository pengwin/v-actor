//! Pure Sans-IO actor garbage collection policy.

/// Tracked activity state for a single virtual actor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackedActor {
    /// Last observed sent message count.
    pub sent_counter: usize,
    /// Last observed processed message count.
    pub processed_counter: usize,
    /// Monotonic timestamp (in milliseconds) of last observed activity.
    pub last_activity_ms: u64,
}

/// Current snapshot of an actor observed during a GC pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActorObservation {
    /// Whether the actor is in a terminal lifecycle state.
    pub is_terminal: bool,
    /// Whether actor stats were available (`false` if context already dropped).
    pub has_stats: bool,
    /// Current sent message count (valid when `has_stats == true`).
    pub sent_messages: usize,
    /// Current processed message count (valid when `has_stats == true`).
    pub processed_messages: usize,
}

/// Action to perform for an actor during a GC pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GcAction {
    /// Remove the actor from the GC table and runtime registry.
    Remove,
    /// Keep the actor alive (updated tracker state returned).
    KeepActive,
    /// Trigger graceful shutdown on the idle actor.
    GracefulShutdown,
}

/// Output of evaluating one actor in a GC pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GcStep {
    /// Updated tracker state (used when `action != GcAction::Remove`).
    pub tracker: TrackedActor,
    /// Decision for the actor.
    pub action: GcAction,
}

/// Scheduling decision for the overall GC pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GcPassSchedule {
    /// No actors tracked; stop periodic collection.
    StopCollection,
    /// Actors exist and `start_gc` is set; schedule the next GC tick.
    ScheduleNextTick,
    /// Actors exist and `start_gc` is false; run this pass without rescheduling.
    RunOnce,
}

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

#[cfg(test)]
mod tests {
    use super::{
        ActorObservation, GcAction, GcPassSchedule, TrackedActor, evaluate_gc_actor,
        evaluate_gc_pass,
    };

    #[test]
    fn test_gc_pass_schedule() {
        assert_eq!(evaluate_gc_pass(0, true), GcPassSchedule::StopCollection);
        assert_eq!(evaluate_gc_pass(0, false), GcPassSchedule::StopCollection);
        assert_eq!(evaluate_gc_pass(3, true), GcPassSchedule::ScheduleNextTick);
        assert_eq!(evaluate_gc_pass(3, false), GcPassSchedule::RunOnce);
    }

    #[test]
    fn test_gc_actor_transitions() {
        let tracker = TrackedActor {
            sent_counter: 1,
            processed_counter: 1,
            last_activity_ms: 100,
        };

        // Activity resets idle timer
        let s1 = evaluate_gc_actor(
            tracker,
            ActorObservation {
                is_terminal: false,
                has_stats: true,
                sent_messages: 2,
                processed_messages: 1,
            },
            500,
            50,
        );
        assert_eq!(s1.action, GcAction::KeepActive);
        assert_eq!(s1.tracker.last_activity_ms, 500);

        // Idle past timeout triggers graceful shutdown
        let s2 = evaluate_gc_actor(
            s1.tracker,
            ActorObservation {
                is_terminal: false,
                has_stats: true,
                sent_messages: 2,
                processed_messages: 1,
            },
            550,
            50,
        );
        assert_eq!(s2.action, GcAction::GracefulShutdown);

        // Terminal or missing stats triggers removal
        let s3 = evaluate_gc_actor(
            s1.tracker,
            ActorObservation {
                is_terminal: true,
                has_stats: false,
                sent_messages: 0,
                processed_messages: 0,
            },
            600,
            50,
        );
        assert_eq!(s3.action, GcAction::Remove);
    }
}
