use rstest::rstest;

use super::{ExecutorStartDecision, ExecutorStartEvent, decide_executor_start};

#[rstest]
#[case(ExecutorStartEvent::ActorStarted, ExecutorStartDecision::Started)]
#[case(
    ExecutorStartEvent::JoinTimedOut,
    ExecutorStartDecision::StartWaitTimeout
)]
#[case(
    ExecutorStartEvent::PollTimedOut,
    ExecutorStartDecision::StartWaitTimeout
)]
#[case(
    ExecutorStartEvent::ActorContextDropped,
    ExecutorStartDecision::StartWaitTimeout
)]
#[case(
    ExecutorStartEvent::ThreadFinishedOk,
    ExecutorStartDecision::ThreadFinishedWithoutErrors
)]
#[case(ExecutorStartEvent::ThreadFailed, ExecutorStartDecision::ThreadFailed)]
fn test_decide_executor_start_only_actor_started_succeeds(
    #[case] event: ExecutorStartEvent,
    #[case] expected: ExecutorStartDecision,
) {
    assert_eq!(decide_executor_start(event), expected);
}
