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
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_terminal_for_finished() {
        assert!(ActorLifecycleState::Finished.is_terminal());
    }

    #[test]
    fn test_is_terminal_for_context_dropped() {
        assert!(ActorLifecycleState::ContextDropped.is_terminal());
    }

    #[test]
    fn test_is_terminal_for_stopped() {
        assert!(ActorLifecycleState::Stopped.is_terminal());
    }

    #[test]
    fn test_is_not_terminal_for_starting() {
        assert!(!ActorLifecycleState::Starting.is_terminal());
    }

    #[test]
    fn test_is_not_terminal_for_started() {
        assert!(!ActorLifecycleState::Started.is_terminal());
    }

    #[test]
    fn test_is_not_terminal_for_gracefully_stopped() {
        assert!(!ActorLifecycleState::GracefullyStopped.is_terminal());
    }

    #[test]
    fn test_debug_format() {
        assert_eq!(format!("{:?}", ActorLifecycleState::Starting), "Starting");
        assert_eq!(format!("{:?}", ActorLifecycleState::Started), "Started");
        assert_eq!(format!("{:?}", ActorLifecycleState::Stopped), "Stopped");
    }

    #[test]
    fn test_equality() {
        assert_eq!(ActorLifecycleState::Starting, ActorLifecycleState::Starting);
        assert_ne!(ActorLifecycleState::Starting, ActorLifecycleState::Started);
    }
}
