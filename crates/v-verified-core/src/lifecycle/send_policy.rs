use super::ActorLifecycleState;

/// Reason why sending a message to a mailbox was rejected with a retryable actor-stopped error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendRejectReason {
    /// Actor context has been dropped.
    ContextDropped,
    /// Graceful cancellation was requested.
    GracefulCancellationRequested,
    /// Actor task has finished.
    TaskFinished,
}

/// Decision made before sending an envelope to an actor's mailbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendDecision {
    /// Sending to the mailbox is allowed (`Starting` or `Started`).
    Allow,
    /// Actor was stopped via cancellation (`Stopped`); reject as cancelled.
    RejectCancelled,
    /// Actor is stopping or stopped with a specific retryable reason.
    RejectStopped(SendRejectReason),
}

/// Evaluates whether a message may be sent to an actor in `state`.
#[must_use]
pub const fn check_send(state: ActorLifecycleState) -> SendDecision {
    match state {
        ActorLifecycleState::Starting | ActorLifecycleState::Started => SendDecision::Allow,
        ActorLifecycleState::Stopped => SendDecision::RejectCancelled,
        ActorLifecycleState::ContextDropped => {
            SendDecision::RejectStopped(SendRejectReason::ContextDropped)
        }
        ActorLifecycleState::Finished => {
            SendDecision::RejectStopped(SendRejectReason::TaskFinished)
        }
        ActorLifecycleState::GracefullyStopped => {
            SendDecision::RejectStopped(SendRejectReason::GracefulCancellationRequested)
        }
    }
}

/// Action to take when retrying a failed local send after an `ActorStopped` error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryAction {
    /// Wait for the gracefully stopping actor to finish before re-acquiring and retrying.
    WaitForFinishThenRetry,
    /// Immediately re-acquire the actor reference and retry sending.
    RetryImmediately,
}

/// Decides whether the sender should wait for the actor to finish before retrying.
#[must_use]
pub const fn decide_retry(
    reason: SendRejectReason,
    current_state: ActorLifecycleState,
) -> RetryAction {
    if matches!(reason, SendRejectReason::GracefulCancellationRequested)
        && !current_state.is_terminal()
    {
        RetryAction::WaitForFinishThenRetry
    } else {
        RetryAction::RetryImmediately
    }
}
