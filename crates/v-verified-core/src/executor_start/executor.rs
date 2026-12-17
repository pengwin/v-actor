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
