use rstest::rstest;

use super::{ActorSpawnDecision, ActorSpawnEvent, decide_actor_spawn};

#[rstest]
#[case(ActorSpawnEvent::ActorStarted, ActorSpawnDecision::Started)]
#[case(ActorSpawnEvent::RuntimeCancelled, ActorSpawnDecision::Cancelled)]
#[case(
    ActorSpawnEvent::TaskPollTimedOut,
    ActorSpawnDecision::StartWaitTimeout
)]
#[case(
    ActorSpawnEvent::TaskJoinTimedOut,
    ActorSpawnDecision::StartWaitTimeout
)]
#[case(
    ActorSpawnEvent::TaskFinishedWithoutError,
    ActorSpawnDecision::ActorFinishedWithoutError
)]
#[case(
    ActorSpawnEvent::TaskFinishedWithError,
    ActorSpawnDecision::ActorFinishedWithError
)]
fn test_decide_actor_spawn_only_actor_started_succeeds(
    #[case] event: ActorSpawnEvent,
    #[case] expected: ActorSpawnDecision,
) {
    assert_eq!(decide_actor_spawn(event), expected);
}
