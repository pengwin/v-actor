use crate::lifecycle::{ActorLifecycleState, RetryAction, SendRejectReason, decide_retry};

/// Attempt stage for local message delivery (`send_local`, `dispatch_local`, `send_envelope`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryState {
    /// First delivery attempt.
    InitialAttempt,
    /// Single retry attempt after a retryable `ActorStopped` error.
    RetryAttempt,
    /// Delivery finished (succeeded or failed).
    Done,
}

/// Classification of a local delivery error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryError {
    /// Actor stopped with a retryable reason; `has_payload` indicates the message was recovered.
    RetryableStopped {
        /// Reason the actor rejected the message.
        reason: SendRejectReason,
        /// Whether the undelivered payload was returned for retry.
        has_payload: bool,
    },
    /// Error is not retryable.
    NonRetryable,
}

/// Effect emitted by [`LocalDeliveryMachine::on_error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryEffect {
    /// Wait for the gracefully stopping actor to finish, then re-acquire and retry once.
    WaitForFinishThenRetry,
    /// Immediately re-acquire the actor reference and retry once.
    RetryImmediately,
    /// Do not retry; return the error to the caller.
    Fail,
}

/// Pure Sans-IO bounded-retry delivery machine shared by `send_local`, `dispatch_local`,
/// and `send_envelope`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalDeliveryMachine {
    /// Current delivery stage.
    pub state: DeliveryState,
}

/// Output of [`LocalDeliveryMachine::on_error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeliveryStep {
    /// Updated delivery machine state.
    pub machine: LocalDeliveryMachine,
    /// Effect to execute.
    pub effect: DeliveryEffect,
}

impl LocalDeliveryMachine {
    /// Creates a new [`LocalDeliveryMachine`] at [`DeliveryState::InitialAttempt`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: DeliveryState::InitialAttempt,
        }
    }

    /// Decides whether to wait+retry, retry immediately, or fail after a send/dispatch error.
    ///
    /// Formally verified in Lean 4: allows at most one retry and never waits on a terminal actor.
    #[must_use]
    pub const fn on_error(
        self,
        err: DeliveryError,
        actor_state: ActorLifecycleState,
    ) -> DeliveryStep {
        match (self.state, err) {
            (
                DeliveryState::InitialAttempt,
                DeliveryError::RetryableStopped {
                    reason,
                    has_payload: true,
                },
            ) => {
                let effect = match decide_retry(reason, actor_state) {
                    RetryAction::WaitForFinishThenRetry => DeliveryEffect::WaitForFinishThenRetry,
                    RetryAction::RetryImmediately => DeliveryEffect::RetryImmediately,
                };
                DeliveryStep {
                    machine: Self {
                        state: DeliveryState::RetryAttempt,
                    },
                    effect,
                }
            }
            _ => DeliveryStep {
                machine: Self {
                    state: DeliveryState::Done,
                },
                effect: DeliveryEffect::Fail,
            },
        }
    }
}

impl Default for LocalDeliveryMachine {
    fn default() -> Self {
        Self::new()
    }
}
