use proptest::prelude::*;
use rstest::{fixture, rstest};

use v_verified_core::directory::{DirectoryEffect, DirectoryState};

use super::{RemoteEvent, RemoteSystem};

#[fixture]
fn system() -> RemoteSystem {
    RemoteSystem::new()
}

/// A system whose instance `0` runs on shard `1`, and the owner knows it.
#[fixture]
fn active(system: RemoteSystem) -> RemoteSystem {
    [
        RemoteEvent::Request { placement: 1 },
        RemoteEvent::DeliverActivation,
        RemoteEvent::HostActivated,
        RemoteEvent::DeliverActivated,
    ]
    .into_iter()
    .fold(system, |system, event| system.step(event).system)
}

#[rstest]
fn test_a_second_copy_of_activate_creates_nothing(system: RemoteSystem) {
    let twice = [
        RemoteEvent::Request { placement: 1 },
        RemoteEvent::DeliverActivation,
        RemoteEvent::DeliverActivation,
    ]
    .into_iter()
    .fold(system, |system, event| system.step(event).system);

    assert!(twice.instance_exists());
    assert!(!twice.doubled);
}

#[rstest]
fn test_the_owner_waits_until_activated_arrives(system: RemoteSystem) {
    let created = [
        RemoteEvent::Request { placement: 1 },
        RemoteEvent::DeliverActivation,
        RemoteEvent::HostActivated,
    ]
    .into_iter()
    .fold(system, |system, event| system.step(event).system);
    let parked = created.step(RemoteEvent::Request { placement: 2 });

    assert_eq!(parked.effect, Some(DirectoryEffect::Wait));
}

#[rstest]
fn test_a_late_copy_of_released_leaves_the_next_instance_alone(active: RemoteSystem) {
    let moved = [
        RemoteEvent::Migrate { to: 2 },
        RemoteEvent::HostReleased,
        RemoteEvent::DeliverReleased,
        RemoteEvent::DeliverReleased,
    ]
    .into_iter()
    .fold(active, |system, event| system.step(event).system);

    assert_eq!(
        moved.entry.state,
        DirectoryState::Activating {
            shard: 2,
            generation: 1
        }
    );
    assert!(!moved.doubled);
}

#[rstest]
fn test_a_migrated_instance_takes_the_requests(active: RemoteSystem) {
    let moved = [
        RemoteEvent::Migrate { to: 2 },
        RemoteEvent::HostReleased,
        RemoteEvent::DeliverReleased,
        RemoteEvent::DeliverActivation,
        RemoteEvent::HostActivated,
        RemoteEvent::DeliverActivated,
        RemoteEvent::DeliverActivated,
    ]
    .into_iter()
    .fold(active, |system, event| system.step(event).system);
    let routed = moved.step(RemoteEvent::Request { placement: 3 });

    assert_eq!(
        routed.effect,
        Some(DirectoryEffect::Route {
            shard: 2,
            generation: 1
        })
    );
    assert!(!routed.system.misrouted);
}

proptest! {
    /// No sequence of requests, migrations, deactivations, host reports, copies of messages
    /// and lost messages, in any order, creates a second instance or sends anything to an
    /// instance the entry does not track.
    #[test]
    fn prop_no_sequence_doubles_or_misroutes_an_instance(
        events in proptest::collection::vec(
            prop_oneof![
                (0u32..3).prop_map(|placement| RemoteEvent::Request { placement }),
                (0u32..3).prop_map(|to| RemoteEvent::Migrate { to }),
                Just(RemoteEvent::Deactivate),
                Just(RemoteEvent::DeliverActivation),
                Just(RemoteEvent::HostActivated),
                Just(RemoteEvent::DeliverActivated),
                Just(RemoteEvent::DropActivated),
                Just(RemoteEvent::HostReleased),
                Just(RemoteEvent::DeliverReleased),
                Just(RemoteEvent::DropReleased),
            ],
            0..96,
        )
    ) {
        let system = events
            .into_iter()
            .fold(RemoteSystem::new(), |system, event| system.step(event).system);

        prop_assert!(!system.doubled);
        prop_assert!(!system.misrouted);
    }
}
