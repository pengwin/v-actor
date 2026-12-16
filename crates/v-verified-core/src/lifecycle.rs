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

/// Type-safe monotonic bitset of actor lifecycle flags, backed by a single `u8`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct LifecycleFlags(u8);

impl LifecycleFlags {
    /// Empty bitset (no flags set, resolves to [`ActorLifecycleState::Starting`]).
    pub const EMPTY: Self = Self(0b0000_0000);
    /// Actor has notified that it started.
    pub const STARTED: Self = Self(0b0000_0001);
    /// Graceful shutdown has been requested.
    pub const GRACEFUL_STOPPED: Self = Self(0b0000_0010);
    /// Immediate stop has been requested.
    pub const STOPPED: Self = Self(0b0000_0100);
    /// Actor task has notified completion.
    pub const FINISHED: Self = Self(0b0000_1000);
    /// Actor context has been dropped.
    pub const CONTEXT_DROPPED: Self = Self(0b0001_0000);

    /// Creates initial lifecycle flags with all flags unset (`Starting`).
    #[must_use]
    pub const fn new() -> Self {
        Self::EMPTY
    }

    /// Wraps a raw `u8` bitmask.
    #[must_use]
    pub const fn from_raw(bits: u8) -> Self {
        Self(bits)
    }

    /// Returns the underlying raw `u8` bitmask for atomic storage.
    #[must_use]
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// Returns the bitwise union of two flag sets.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Returns `true` if all bits in `other` are set in `self`.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Returns `true` if any bit in `other` is set in `self`.
    #[must_use]
    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    /// Resolves the current [`ActorLifecycleState`] according to state precedence:
    /// `ContextDropped > Finished > Stopped > GracefullyStopped > Started > Starting`.
    #[must_use]
    pub const fn resolve(self) -> ActorLifecycleState {
        if self.intersects(Self::CONTEXT_DROPPED) {
            return ActorLifecycleState::ContextDropped;
        }
        if self.intersects(Self::FINISHED) {
            return ActorLifecycleState::Finished;
        }
        if self.intersects(Self::STOPPED) {
            return ActorLifecycleState::Stopped;
        }
        if self.intersects(Self::GRACEFUL_STOPPED) {
            return ActorLifecycleState::GracefullyStopped;
        }
        if self.intersects(Self::STARTED) {
            return ActorLifecycleState::Started;
        }
        ActorLifecycleState::Starting
    }

    /// Applies a monotonic [`LifecycleEvent`] and returns the updated flags.
    #[must_use]
    pub const fn apply_event(self, event: LifecycleEvent) -> Self {
        self.union(event.mask())
    }
}

impl Default for LifecycleFlags {
    fn default() -> Self {
        Self::new()
    }
}

impl core::ops::BitOr for LifecycleFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        self.union(rhs)
    }
}

impl core::ops::BitOrAssign for LifecycleFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        *self = self.union(rhs);
    }
}

impl From<u8> for LifecycleFlags {
    fn from(bits: u8) -> Self {
        Self::from_raw(bits)
    }
}

impl From<LifecycleFlags> for u8 {
    fn from(flags: LifecycleFlags) -> Self {
        flags.bits()
    }
}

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
    pub const fn mask(&self) -> LifecycleFlags {
        match self {
            Self::Start => LifecycleFlags::STARTED,
            Self::GracefulShutdown => LifecycleFlags::GRACEFUL_STOPPED,
            Self::Stop => LifecycleFlags::STOPPED,
            Self::Finish => LifecycleFlags::FINISHED,
            Self::DropContext => LifecycleFlags::GRACEFUL_STOPPED
                .union(LifecycleFlags::STOPPED)
                .union(LifecycleFlags::FINISHED)
                .union(LifecycleFlags::CONTEXT_DROPPED),
        }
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
            let flags = LifecycleFlags::from(raw);
            assert_eq!(u8::from(flags), raw);
            for event in events {
                assert_eq!(flags.apply_event(event), flags | event.mask());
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
