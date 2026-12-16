//! Pure Sans-IO actor reference acquisition and retry state machine.

use crate::lifecycle::{ActorLifecycleState, RetryAction, SendRejectReason, decide_retry};

/// State of acquiring a live `ActorRef` with at most one registry retry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefAcquireState {
    /// Checking the cached `ActorRef`.
    CheckCached,
    /// Checking the first reference fetched from the registry.
    FetchedFirst,
    /// Checking the retry reference fetched from the registry.
    FetchedRetry,
    /// Acquisition has terminated.
    Done,
}

/// Effect emitted by [`RefAcquireMachine::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefAcquireEffect {
    /// Use the current non-terminal `ActorRef` (`update_cache == true` means swap cache).
    UseRef {
        /// Whether the local address cache should be updated with this reference.
        update_cache: bool,
    },
    /// Fetch a fresh `ActorRef` from the runtime registry.
    FetchFromRegistry,
    /// Fail acquisition because the fetched reference is still terminal.
    FailHandleDropped,
}

/// Pure Sans-IO state machine for `LocalActorAddress::get_actor_ref`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefAcquireMachine {
    /// Current acquisition stage.
    pub state: RefAcquireState,
}

/// Output of one [`RefAcquireMachine::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefAcquireStep {
    /// Next machine state.
    pub machine: RefAcquireMachine,
    /// Effect to execute.
    pub effect: RefAcquireEffect,
}

impl RefAcquireMachine {
    /// Creates a new [`RefAcquireMachine`] starting at [`RefAcquireState::CheckCached`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: RefAcquireState::CheckCached,
        }
    }

    /// Advances the acquisition machine given whether the currently inspected `ActorRef` is terminal.
    #[must_use]
    pub const fn step(self, ref_is_terminal: bool) -> RefAcquireStep {
        match self.state {
            RefAcquireState::CheckCached => {
                if ref_is_terminal {
                    RefAcquireStep {
                        machine: Self {
                            state: RefAcquireState::FetchedFirst,
                        },
                        effect: RefAcquireEffect::FetchFromRegistry,
                    }
                } else {
                    RefAcquireStep {
                        machine: Self {
                            state: RefAcquireState::Done,
                        },
                        effect: RefAcquireEffect::UseRef {
                            update_cache: false,
                        },
                    }
                }
            }
            RefAcquireState::FetchedFirst => {
                if ref_is_terminal {
                    RefAcquireStep {
                        machine: Self {
                            state: RefAcquireState::FetchedRetry,
                        },
                        effect: RefAcquireEffect::FetchFromRegistry,
                    }
                } else {
                    RefAcquireStep {
                        machine: Self {
                            state: RefAcquireState::Done,
                        },
                        effect: RefAcquireEffect::UseRef { update_cache: true },
                    }
                }
            }
            RefAcquireState::FetchedRetry => {
                if ref_is_terminal {
                    RefAcquireStep {
                        machine: Self {
                            state: RefAcquireState::Done,
                        },
                        effect: RefAcquireEffect::FailHandleDropped,
                    }
                } else {
                    RefAcquireStep {
                        machine: Self {
                            state: RefAcquireState::Done,
                        },
                        effect: RefAcquireEffect::UseRef { update_cache: true },
                    }
                }
            }
            RefAcquireState::Done => RefAcquireStep {
                machine: self,
                effect: RefAcquireEffect::FailHandleDropped,
            },
        }
    }
}

impl Default for RefAcquireMachine {
    fn default() -> Self {
        Self::new()
    }
}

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

#[cfg(test)]
mod tests {
    use crate::lifecycle::{ActorLifecycleState, SendRejectReason};

    use super::{
        DeliveryEffect, DeliveryError, DeliveryState, LocalDeliveryMachine, RefAcquireEffect,
        RefAcquireMachine, RefAcquireState,
    };

    #[test]
    fn test_local_delivery_machine_bounded_retry() {
        let m = LocalDeliveryMachine::new();
        let err = DeliveryError::RetryableStopped {
            reason: SendRejectReason::GracefulCancellationRequested,
            has_payload: true,
        };

        let s1 = m.on_error(err, ActorLifecycleState::GracefullyStopped);
        assert_eq!(s1.machine.state, DeliveryState::RetryAttempt);
        assert_eq!(s1.effect, DeliveryEffect::WaitForFinishThenRetry);

        // Second error must never retry again
        let s2 = s1
            .machine
            .on_error(err, ActorLifecycleState::GracefullyStopped);
        assert_eq!(s2.machine.state, DeliveryState::Done);
        assert_eq!(s2.effect, DeliveryEffect::Fail);

        // Terminal state skips waiting and retries immediately
        let s_term = m.on_error(err, ActorLifecycleState::Finished);
        assert_eq!(s_term.machine.state, DeliveryState::RetryAttempt);
        assert_eq!(s_term.effect, DeliveryEffect::RetryImmediately);

        // Missing payload or non-retryable error fails immediately
        let s_no_payload = m.on_error(
            DeliveryError::RetryableStopped {
                reason: SendRejectReason::ContextDropped,
                has_payload: false,
            },
            ActorLifecycleState::ContextDropped,
        );
        assert_eq!(s_no_payload.effect, DeliveryEffect::Fail);
        assert_eq!(
            m.on_error(DeliveryError::NonRetryable, ActorLifecycleState::Started)
                .effect,
            DeliveryEffect::Fail
        );
    }

    #[test]
    fn test_cached_non_terminal_succeeds_immediately() {
        let s = RefAcquireMachine::new().step(false);
        assert_eq!(s.machine.state, RefAcquireState::Done);
        assert_eq!(
            s.effect,
            RefAcquireEffect::UseRef {
                update_cache: false
            }
        );
    }

    #[test]
    fn test_retry_succeeds_when_second_ref_is_non_terminal() {
        let s1 = RefAcquireMachine::new().step(true);
        assert_eq!(s1.effect, RefAcquireEffect::FetchFromRegistry);
        let s2 = s1.machine.step(true);
        assert_eq!(s2.effect, RefAcquireEffect::FetchFromRegistry);
        let s3 = s2.machine.step(false);
        assert_eq!(s3.machine.state, RefAcquireState::Done);
        assert_eq!(s3.effect, RefAcquireEffect::UseRef { update_cache: true });
    }

    #[test]
    fn test_retry_fails_when_second_ref_also_terminal() {
        let s1 = RefAcquireMachine::new().step(true);
        let s2 = s1.machine.step(true);
        let s3 = s2.machine.step(true);
        assert_eq!(s3.machine.state, RefAcquireState::Done);
        assert_eq!(s3.effect, RefAcquireEffect::FailHandleDropped);
    }
}
