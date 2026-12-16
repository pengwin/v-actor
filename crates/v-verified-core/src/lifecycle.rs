//! Pure actor lifecycle state machine and mailbox send/retry policy
//! extracted from `v-core` for formal verification in Lean 4 via Aeneas.

/// Actor lifecycle states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorLifecycleState {
    /// Actor is starting.
    Starting,
    /// Actor has started.
    Started,
    /// Actor stopped immediately via cancellation.
    Stopped,
    /// Actor task has finished.
    Finished,
    /// Actor is gracefully stopping.
    GracefullyStopped,
    /// Actor context is dropped or not initialized.
    ContextDropped,
}

impl ActorLifecycleState {
    /// Returns `true` if the actor is in a terminal state
    /// ([`ActorLifecycleState::Finished`], [`ActorLifecycleState::ContextDropped`],
    /// or [`ActorLifecycleState::Stopped`]).
    #[must_use]
    pub const fn is_terminal(&self) -> bool {
        matches!(self, Self::Finished | Self::ContextDropped | Self::Stopped)
    }
}

/// Bit flag for [`LifecycleFlags::started`].
pub const BIT_STARTED: u8 = 0x01;
/// Bit flag for [`LifecycleFlags::graceful_stopped`].
pub const BIT_GRACEFUL_STOPPED: u8 = 0x02;
/// Bit flag for [`LifecycleFlags::stopped`].
pub const BIT_STOPPED: u8 = 0x04;
/// Bit flag for [`LifecycleFlags::finished`].
pub const BIT_FINISHED: u8 = 0x08;
/// Bit flag for [`LifecycleFlags::context_dropped`].
pub const BIT_CONTEXT_DROPPED: u8 = 0x10;

/// Monotonic lifecycle transition events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleEvent {
    /// Actor finished initialization and started processing messages.
    Start,
    /// Graceful shutdown was requested.
    GracefulShutdown,
    /// Immediate stop was requested.
    Stop,
    /// Actor task finished execution.
    Finish,
    /// Actor context was dropped.
    DropContext,
}

impl LifecycleEvent {
    /// Returns the bitmask applied by `AtomicU8::fetch_or` for this event.
    #[must_use]
    pub const fn mask(&self) -> u8 {
        match self {
            Self::Start => BIT_STARTED,
            Self::GracefulShutdown => BIT_GRACEFUL_STOPPED,
            Self::Stop => BIT_STOPPED,
            Self::Finish => BIT_FINISHED,
            Self::DropContext => {
                BIT_GRACEFUL_STOPPED | BIT_STOPPED | BIT_FINISHED | BIT_CONTEXT_DROPPED
            }
        }
    }
}

/// Monotonic lifecycle flags observed for an actor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct LifecycleFlags {
    /// Whether the actor has notified that it started.
    pub started: bool,
    /// Whether graceful shutdown has been requested.
    pub graceful_stopped: bool,
    /// Whether immediate stop has been requested.
    pub stopped: bool,
    /// Whether the actor task has notified completion.
    pub finished: bool,
    /// Whether the actor context has been dropped.
    pub context_dropped: bool,
}

impl LifecycleFlags {
    /// Creates initial lifecycle flags with all flags unset (`Starting`).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            started: false,
            graceful_stopped: false,
            stopped: false,
            finished: false,
            context_dropped: false,
        }
    }

    /// Encodes the flags into a compact `u8` bitmask for atomic storage.
    #[must_use]
    pub const fn to_bits(&self) -> u8 {
        let mut bits = 0u8;
        if self.started {
            bits |= BIT_STARTED;
        }
        if self.graceful_stopped {
            bits |= BIT_GRACEFUL_STOPPED;
        }
        if self.stopped {
            bits |= BIT_STOPPED;
        }
        if self.finished {
            bits |= BIT_FINISHED;
        }
        if self.context_dropped {
            bits |= BIT_CONTEXT_DROPPED;
        }
        bits
    }

    /// Decodes a `u8` bitmask back into [`LifecycleFlags`].
    #[must_use]
    pub const fn from_bits(bits: u8) -> Self {
        Self {
            started: (bits & BIT_STARTED) != 0,
            graceful_stopped: (bits & BIT_GRACEFUL_STOPPED) != 0,
            stopped: (bits & BIT_STOPPED) != 0,
            finished: (bits & BIT_FINISHED) != 0,
            context_dropped: (bits & BIT_CONTEXT_DROPPED) != 0,
        }
    }

    /// Resolves the current [`ActorLifecycleState`] according to state precedence:
    /// `ContextDropped > Finished > Stopped > GracefullyStopped > Started > Starting`.
    #[must_use]
    pub const fn resolve(&self) -> ActorLifecycleState {
        if self.context_dropped {
            return ActorLifecycleState::ContextDropped;
        }
        if self.finished {
            return ActorLifecycleState::Finished;
        }
        if self.stopped {
            return ActorLifecycleState::Stopped;
        }
        if self.graceful_stopped {
            return ActorLifecycleState::GracefullyStopped;
        }
        if self.started {
            return ActorLifecycleState::Started;
        }
        ActorLifecycleState::Starting
    }

    /// Applies a monotonic [`LifecycleEvent`] and returns the updated flags.
    #[must_use]
    pub const fn apply_event(self, event: LifecycleEvent) -> Self {
        match event {
            LifecycleEvent::Start => Self {
                started: true,
                ..self
            },
            LifecycleEvent::GracefulShutdown => Self {
                graceful_stopped: true,
                ..self
            },
            LifecycleEvent::Stop => Self {
                stopped: true,
                ..self
            },
            LifecycleEvent::Finish => Self {
                finished: true,
                ..self
            },
            LifecycleEvent::DropContext => Self {
                started: self.started,
                graceful_stopped: true,
                stopped: true,
                finished: true,
                context_dropped: true,
            },
        }
    }
}

impl Default for LifecycleFlags {
    fn default() -> Self {
        Self::new()
    }
}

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

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::{
        ActorLifecycleState, LifecycleEvent, LifecycleFlags, RetryAction, SendDecision,
        SendRejectReason, check_send, decide_retry,
    };

    #[rstest]
    #[case(ActorLifecycleState::Starting, false)]
    #[case(ActorLifecycleState::Started, false)]
    #[case(ActorLifecycleState::GracefullyStopped, false)]
    #[case(ActorLifecycleState::Stopped, true)]
    #[case(ActorLifecycleState::Finished, true)]
    #[case(ActorLifecycleState::ContextDropped, true)]
    fn test_is_terminal(#[case] state: ActorLifecycleState, #[case] expected: bool) {
        assert_eq!(state.is_terminal(), expected);
    }

    #[test]
    fn test_bitmask_roundtrip_and_events() {
        let events = [
            LifecycleEvent::Start,
            LifecycleEvent::GracefulShutdown,
            LifecycleEvent::Stop,
            LifecycleEvent::Finish,
            LifecycleEvent::DropContext,
        ];
        for raw in 0u8..32u8 {
            let flags = LifecycleFlags::from_bits(raw);
            assert_eq!(flags.to_bits(), raw);
            for event in events {
                let via_event = flags.apply_event(event);
                let via_bits = LifecycleFlags::from_bits(flags.to_bits() | event.mask());
                assert_eq!(via_bits, via_event);
            }
        }
    }

    #[test]
    fn test_resolve_precedence() {
        let flags = LifecycleFlags::new();
        assert_eq!(flags.resolve(), ActorLifecycleState::Starting);

        let flags = flags.apply_event(LifecycleEvent::Start);
        assert_eq!(flags.resolve(), ActorLifecycleState::Started);

        let flags = flags.apply_event(LifecycleEvent::GracefulShutdown);
        assert_eq!(flags.resolve(), ActorLifecycleState::GracefullyStopped);

        let flags = flags.apply_event(LifecycleEvent::Stop);
        assert_eq!(flags.resolve(), ActorLifecycleState::Stopped);

        let flags = flags.apply_event(LifecycleEvent::Finish);
        assert_eq!(flags.resolve(), ActorLifecycleState::Finished);

        let flags = flags.apply_event(LifecycleEvent::DropContext);
        assert_eq!(flags.resolve(), ActorLifecycleState::ContextDropped);
    }

    #[rstest]
    #[case(ActorLifecycleState::Starting, SendDecision::Allow)]
    #[case(ActorLifecycleState::Started, SendDecision::Allow)]
    #[case(ActorLifecycleState::Stopped, SendDecision::RejectCancelled)]
    #[case(
        ActorLifecycleState::GracefullyStopped,
        SendDecision::RejectStopped(SendRejectReason::GracefulCancellationRequested)
    )]
    #[case(
        ActorLifecycleState::Finished,
        SendDecision::RejectStopped(SendRejectReason::TaskFinished)
    )]
    #[case(
        ActorLifecycleState::ContextDropped,
        SendDecision::RejectStopped(SendRejectReason::ContextDropped)
    )]
    fn test_check_send(#[case] state: ActorLifecycleState, #[case] expected: SendDecision) {
        assert_eq!(check_send(state), expected);
    }

    #[rstest]
    #[case(
        SendRejectReason::GracefulCancellationRequested,
        ActorLifecycleState::GracefullyStopped,
        RetryAction::WaitForFinishThenRetry
    )]
    #[case(
        SendRejectReason::GracefulCancellationRequested,
        ActorLifecycleState::Finished,
        RetryAction::RetryImmediately
    )]
    #[case(
        SendRejectReason::ContextDropped,
        ActorLifecycleState::ContextDropped,
        RetryAction::RetryImmediately
    )]
    #[case(
        SendRejectReason::TaskFinished,
        ActorLifecycleState::Finished,
        RetryAction::RetryImmediately
    )]
    fn test_decide_retry(
        #[case] reason: SendRejectReason,
        #[case] state: ActorLifecycleState,
        #[case] expected: RetryAction,
    ) {
        assert_eq!(decide_retry(reason, state), expected);
    }
}
