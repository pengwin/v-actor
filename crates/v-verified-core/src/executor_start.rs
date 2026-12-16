//! Pure Sans-IO executor startup race resolution and mailbox capacity validation.

/// Outcome observed from racing `wait_for_start` against `wait_thread`
/// during `SingleThreadedExecutor::start_inner`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutorStartEvent {
    /// Spawner actor notified that it started successfully.
    ActorStarted,
    /// Spawner actor context was dropped before starting.
    ActorContextDropped,
    /// Thread finish polling timed out (thread is still running, start did not arrive).
    PollTimedOut,
    /// Thread appeared finished, but `join_handle.wait(timeout)` timed out.
    JoinTimedOut,
    /// Executor thread exited cleanly without errors before actor started.
    ThreadFinishedOk,
    /// Executor thread exited with an error.
    ThreadFailed,
}

/// Decision for `SingleThreadedExecutor::start_inner`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutorStartDecision {
    /// Executor started successfully.
    Started,
    /// Startup timed out or context was dropped before start.
    StartWaitTimeout,
    /// Executor thread exited cleanly without reporting an error.
    ThreadFinishedWithoutErrors,
    /// Executor thread failed with an error.
    ThreadFailed,
}

/// Resolves the startup race outcome.
///
/// Formally verified in Lean 4: returns [`ExecutorStartDecision::Started`]
/// if and only if `event == ExecutorStartEvent::ActorStarted`.
#[must_use]
pub const fn decide_executor_start(event: ExecutorStartEvent) -> ExecutorStartDecision {
    match event {
        ExecutorStartEvent::ActorStarted => ExecutorStartDecision::Started,
        ExecutorStartEvent::ActorContextDropped
        | ExecutorStartEvent::PollTimedOut
        | ExecutorStartEvent::JoinTimedOut => ExecutorStartDecision::StartWaitTimeout,
        ExecutorStartEvent::ThreadFinishedOk => ExecutorStartDecision::ThreadFinishedWithoutErrors,
        ExecutorStartEvent::ThreadFailed => ExecutorStartDecision::ThreadFailed,
    }
}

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

/// Normalizes a requested bounded mailbox capacity to a valid non-zero size (`>= 1`).
///
/// Prevents panics in bounded MPSC channel implementations (e.g., `tokio::sync::mpsc::channel(0)`).
#[must_use]
pub const fn mailbox_capacity(requested: usize) -> usize {
    if requested == 0 { 1 } else { requested }
}

#[cfg(test)]
mod tests {
    use super::{
        ActorSpawnDecision, ActorSpawnEvent, ExecutorStartDecision, ExecutorStartEvent,
        decide_actor_spawn, decide_executor_start, mailbox_capacity,
    };

    #[test]
    fn test_decide_executor_start_only_actor_started_succeeds() {
        assert_eq!(
            decide_executor_start(ExecutorStartEvent::ActorStarted),
            ExecutorStartDecision::Started
        );
        assert_eq!(
            decide_executor_start(ExecutorStartEvent::JoinTimedOut),
            ExecutorStartDecision::StartWaitTimeout
        );
        assert_eq!(
            decide_executor_start(ExecutorStartEvent::PollTimedOut),
            ExecutorStartDecision::StartWaitTimeout
        );
        assert_eq!(
            decide_executor_start(ExecutorStartEvent::ActorContextDropped),
            ExecutorStartDecision::StartWaitTimeout
        );
        assert_eq!(
            decide_executor_start(ExecutorStartEvent::ThreadFinishedOk),
            ExecutorStartDecision::ThreadFinishedWithoutErrors
        );
        assert_eq!(
            decide_executor_start(ExecutorStartEvent::ThreadFailed),
            ExecutorStartDecision::ThreadFailed
        );
    }

    #[test]
    fn test_decide_actor_spawn_only_actor_started_succeeds() {
        assert_eq!(
            decide_actor_spawn(ActorSpawnEvent::ActorStarted),
            ActorSpawnDecision::Started
        );
        assert_eq!(
            decide_actor_spawn(ActorSpawnEvent::RuntimeCancelled),
            ActorSpawnDecision::Cancelled
        );
        assert_eq!(
            decide_actor_spawn(ActorSpawnEvent::TaskPollTimedOut),
            ActorSpawnDecision::StartWaitTimeout
        );
        assert_eq!(
            decide_actor_spawn(ActorSpawnEvent::TaskJoinTimedOut),
            ActorSpawnDecision::StartWaitTimeout
        );
        assert_eq!(
            decide_actor_spawn(ActorSpawnEvent::TaskFinishedWithoutError),
            ActorSpawnDecision::ActorFinishedWithoutError
        );
        assert_eq!(
            decide_actor_spawn(ActorSpawnEvent::TaskFinishedWithError),
            ActorSpawnDecision::ActorFinishedWithError
        );
    }

    #[test]
    fn test_mailbox_capacity_clamps_zero() {
        assert_eq!(mailbox_capacity(0), 1);
        assert_eq!(mailbox_capacity(1), 1);
        assert_eq!(mailbox_capacity(64), 64);
    }
}
