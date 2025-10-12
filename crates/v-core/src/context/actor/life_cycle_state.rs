/// Actor lifecycle states
#[derive(Debug, PartialEq, Eq)]
pub enum ActorLifecycleState {
    /// Actor is starting
    Starting,
    /// Actor has started
    Started,
    /// Actor stopped
    Stopped,
    /// Actor is finished
    Finished,
    /// Actor is gracefully stopped
    GracefullyStopped,
    /// Actor context is dropped or not initialized
    ContextDropped,
}

impl ActorLifecycleState {
    /// Returns true if the actor is in a terminal state ([`ActorLifecycleState::Finished`], [`ActorLifecycleState::ContextDropped`], [`ActorLifecycleState::Stopped`])
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Finished | Self::ContextDropped | Self::Stopped)
    }
}
