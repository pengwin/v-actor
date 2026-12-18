use proptest::prelude::*;
use rstest::{fixture, rstest};

use super::{DirectoryEffect, DirectoryState, DirectorySystem, SystemEvent};

#[fixture]
fn system() -> DirectorySystem {
    DirectorySystem::new()
}

/// A system whose instance `0` runs on shard `1`.
#[fixture]
fn active(system: DirectorySystem) -> DirectorySystem {
    [
        SystemEvent::Request { placement: 1 },
        SystemEvent::HostActivated,
    ]
    .into_iter()
    .fold(system, |system, event| system.step(event).system)
}

#[rstest]
fn test_a_migrated_instance_moves_to_the_new_shard(active: DirectorySystem) {
    let moved = [
        SystemEvent::Migrate { to: 2 },
        SystemEvent::HostReleased,
        SystemEvent::DeliverReleased,
        SystemEvent::HostActivated,
    ]
    .into_iter()
    .fold(active, |system, event| system.step(event).system);
    let routed = moved.step(SystemEvent::Request { placement: 3 });

    assert_eq!(
        routed.effect,
        Some(DirectoryEffect::Route {
            shard: 2,
            generation: 1
        })
    );
    assert!(!routed.system.doubled);
    assert!(!routed.system.misrouted);
}

#[rstest]
fn test_a_migration_waits_for_the_release_message(active: DirectorySystem) {
    let released = [SystemEvent::Migrate { to: 2 }, SystemEvent::HostReleased]
        .into_iter()
        .fold(active, |system, event| system.step(event).system);

    assert!(!released.instance_exists());
    assert_eq!(
        released.entry.state,
        DirectoryState::Migrating {
            from: 1,
            to: 2,
            generation: 0
        }
    );
}

proptest! {
    /// No sequence of requests, migrations, deactivations and host reports, in any order,
    /// starts a second instance or sends anything to an instance the entry does not track.
    #[test]
    fn prop_no_sequence_doubles_or_misroutes_an_instance(
        events in proptest::collection::vec(
            prop_oneof![
                (0u32..3).prop_map(|placement| SystemEvent::Request { placement }),
                (0u32..3).prop_map(|to| SystemEvent::Migrate { to }),
                Just(SystemEvent::Deactivate),
                Just(SystemEvent::HostActivated),
                Just(SystemEvent::HostReleased),
                Just(SystemEvent::DeliverReleased),
            ],
            0..64,
        )
    ) {
        let system = events
            .into_iter()
            .fold(DirectorySystem::new(), |system, event| system.step(event).system);

        prop_assert!(!system.doubled);
        prop_assert!(!system.misrouted);
    }
}
