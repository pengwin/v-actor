/// Outcome observed from racing runtime cancellation, task completion, and start notification
/// during `ExecutorRef::spawn`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorSpawnEvent {
    /// Actor notified that it started successfully.
    ActorStarted,
    /// Runtime cancellation token fired while waiting for actor start.
    RuntimeCancelled,
    /// Task finish polling timed out before actor started or finished.
    TaskPollTimedOut,
    /// Task appeared finished, but `actor_task.wait(timeout)` returned `None`.
    TaskJoinTimedOut,
    /// Actor task exited cleanly without errors before starting.
    TaskFinishedWithoutError,
    /// Actor task exited with an error before starting.
    TaskFinishedWithError,
}

/// Decision for `ExecutorRef::spawn`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorSpawnDecision {
    /// Actor started successfully.
    Started,
    /// Spawn was cancelled by the runtime cancellation token.
    Cancelled,
    /// Waiting for actor startup timed out.
    StartWaitTimeout,
    /// Actor task finished cleanly without errors before starting.
    ActorFinishedWithoutError,
    /// Actor task finished with an error before starting.
    ActorFinishedWithError,
}

/// Resolves the actor spawn race outcome.
///
/// Formally verified in Lean 4: returns [`ActorSpawnDecision::Started`]
/// if and only if `event == ActorSpawnEvent::ActorStarted`.
#[must_use]
pub const fn decide_actor_spawn(event: ActorSpawnEvent) -> ActorSpawnDecision {
    match event {
        ActorSpawnEvent::ActorStarted => ActorSpawnDecision::Started,
        ActorSpawnEvent::RuntimeCancelled => ActorSpawnDecision::Cancelled,
        ActorSpawnEvent::TaskPollTimedOut | ActorSpawnEvent::TaskJoinTimedOut => {
            ActorSpawnDecision::StartWaitTimeout
        }
        ActorSpawnEvent::TaskFinishedWithoutError => ActorSpawnDecision::ActorFinishedWithoutError,
        ActorSpawnEvent::TaskFinishedWithError => ActorSpawnDecision::ActorFinishedWithError,
    }
}
