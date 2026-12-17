use rstest::rstest;

use super::ActorLifecycleState;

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
