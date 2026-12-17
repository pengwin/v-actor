use rstest::rstest;

use super::ActorLifecycleState;

#[rstest]
#[case(ActorLifecycleState::Starting, false, "Starting")]
#[case(ActorLifecycleState::Started, false, "Started")]
#[case(ActorLifecycleState::GracefullyStopped, false, "GracefullyStopped")]
#[case(ActorLifecycleState::Stopped, true, "Stopped")]
#[case(ActorLifecycleState::Finished, true, "Finished")]
#[case(ActorLifecycleState::ContextDropped, true, "ContextDropped")]
fn test_reexported_state_is_terminal_and_debug(
    #[case] state: ActorLifecycleState,
    #[case] terminal: bool,
    #[case] debug: &str,
) {
    assert_eq!(state.is_terminal(), terminal);
    assert_eq!(format!("{state:?}"), debug);
}

#[rstest]
fn test_equality() {
    assert_eq!(ActorLifecycleState::Starting, ActorLifecycleState::Starting);
    assert_ne!(ActorLifecycleState::Starting, ActorLifecycleState::Started);
}
