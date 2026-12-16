pub use v_verified_core::lifecycle::ActorLifecycleState;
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
