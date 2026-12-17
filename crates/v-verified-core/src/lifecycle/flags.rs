use super::ActorLifecycleState;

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
