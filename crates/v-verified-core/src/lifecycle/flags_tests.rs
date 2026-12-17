use rstest::rstest;

use super::{ActorLifecycleState, LifecycleEvent, LifecycleFlags};

#[rstest]
fn test_bitmask_roundtrip_and_events(
    #[values(
        LifecycleEvent::Start,
        LifecycleEvent::GracefulShutdown,
        LifecycleEvent::Stop,
        LifecycleEvent::Finish,
        LifecycleEvent::DropContext
    )]
    event: LifecycleEvent,
) {
    for raw in 0u8..32u8 {
        assert_eq!(u8::from(LifecycleFlags::from(raw)), raw);
        assert_eq!(
            LifecycleFlags::from(raw).apply_event(event),
            LifecycleFlags::from(raw) | event.mask()
        );
    }
}

#[rstest]
#[case(&[], ActorLifecycleState::Starting)]
#[case(&[LifecycleEvent::Start], ActorLifecycleState::Started)]
#[case(
    &[LifecycleEvent::Start, LifecycleEvent::GracefulShutdown],
    ActorLifecycleState::GracefullyStopped
)]
#[case(
    &[LifecycleEvent::Start, LifecycleEvent::GracefulShutdown, LifecycleEvent::Stop],
    ActorLifecycleState::Stopped
)]
#[case(
    &[
        LifecycleEvent::Start,
        LifecycleEvent::GracefulShutdown,
        LifecycleEvent::Stop,
        LifecycleEvent::Finish,
    ],
    ActorLifecycleState::Finished
)]
#[case(
    &[
        LifecycleEvent::Start,
        LifecycleEvent::GracefulShutdown,
        LifecycleEvent::Stop,
        LifecycleEvent::Finish,
        LifecycleEvent::DropContext,
    ],
    ActorLifecycleState::ContextDropped
)]
fn test_resolve_precedence(
    #[case] events: &[LifecycleEvent],
    #[case] expected: ActorLifecycleState,
) {
    let flags = events.iter().fold(LifecycleFlags::EMPTY, |flags, event| {
        flags.apply_event(*event)
    });

    assert_eq!(flags.resolve(), expected);
}
