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

/// What an activation slot may do with the instance it tracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstancePhase {
    /// The instance accepts messages.
    Live,
    /// A stop was requested, but the instance still exists: it may be handling a message or
    /// saving its state. A new instance of the same id must not start yet.
    Stopping,
    /// The instance no longer exists; its id may be activated again.
    Released,
}

impl ActorLifecycleState {
    /// Returns `true` if the actor is in a terminal state
    /// ([`ActorLifecycleState::Finished`], [`ActorLifecycleState::ContextDropped`],
    /// or [`ActorLifecycleState::Stopped`]).
    #[must_use]
    pub const fn is_terminal(&self) -> bool {
        matches!(self, Self::Finished | Self::ContextDropped | Self::Stopped)
    }

    /// Returns `true` once the instance no longer exists
    /// ([`ActorLifecycleState::Finished`] or [`ActorLifecycleState::ContextDropped`]).
    ///
    /// [`ActorLifecycleState::Stopped`] is terminal but not released: the stop was only
    /// requested, and the actor task has not finished.
    #[must_use]
    pub const fn is_released(&self) -> bool {
        matches!(self, Self::Finished | Self::ContextDropped)
    }

    /// Classifies the state for the activation slot that tracks the instance.
    #[must_use]
    pub const fn phase(&self) -> InstancePhase {
        match self {
            Self::Starting | Self::Started => InstancePhase::Live,
            Self::GracefullyStopped | Self::Stopped => InstancePhase::Stopping,
            Self::Finished | Self::ContextDropped => InstancePhase::Released,
        }
    }
}
