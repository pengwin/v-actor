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
