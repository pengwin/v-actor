use rstest::rstest;

use super::{ActorLifecycleState, InstancePhase};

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

#[rstest]
#[case(ActorLifecycleState::Starting, InstancePhase::Live)]
#[case(ActorLifecycleState::Started, InstancePhase::Live)]
#[case(ActorLifecycleState::GracefullyStopped, InstancePhase::Stopping)]
#[case(ActorLifecycleState::Stopped, InstancePhase::Stopping)]
#[case(ActorLifecycleState::Finished, InstancePhase::Released)]
#[case(ActorLifecycleState::ContextDropped, InstancePhase::Released)]
fn test_phase(#[case] state: ActorLifecycleState, #[case] expected: InstancePhase) {
    assert_eq!(state.phase(), expected);
    assert_eq!(state.is_released(), expected == InstancePhase::Released);
}
