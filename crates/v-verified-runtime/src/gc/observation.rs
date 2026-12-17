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
