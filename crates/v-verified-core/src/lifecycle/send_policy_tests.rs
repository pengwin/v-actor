use rstest::rstest;

use super::{
    ActorLifecycleState, RetryAction, SendDecision, SendRejectReason, check_send, decide_retry,
};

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
