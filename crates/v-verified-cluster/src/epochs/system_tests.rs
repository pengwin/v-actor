use proptest::prelude::*;
use rstest::{fixture, rstest};

use v_verified_core::directory::{DirectoryEffect, DirectoryState};

use super::{EpochEvent, EpochSystem};

/// A system whose instance `0` runs on shard `1`, and the owner of epoch `0` knows it.
#[fixture]
fn active() -> EpochSystem {
    [
        EpochEvent::Request { placement: 1 },
        EpochEvent::DeliverActivation,
        EpochEvent::HostActivated,
        EpochEvent::DeliverActivated,
    ]
    .into_iter()
    .fold(EpochSystem::new(), |system, event| {
        system.step(event).system
    })
}

/// A system whose owner of epoch `0` sent `Activate` for shard `2`, and no copy arrived yet
/// when consensus moved the id to owner `7` in epoch `1`.
#[fixture]
fn reassigned_while_activating() -> EpochSystem {
    [
        EpochEvent::Request { placement: 2 },
        EpochEvent::Reassign { owner: 7 },
    ]
    .into_iter()
    .fold(EpochSystem::new(), |system, event| {
        system.step(event).system
    })
}

#[rstest]
fn test_a_rebuilding_owner_parks_requests(active: EpochSystem) {
    let parked = active
        .step(EpochEvent::Reassign { owner: 7 })
        .system
        .step(EpochEvent::Request { placement: 3 });

    assert_eq!(parked.effect, Some(DirectoryEffect::Wait));
}

#[rstest]
fn test_the_owner_serves_only_after_the_host_answered(active: EpochSystem) {
    let reassigned = active.step(EpochEvent::Reassign { owner: 7 }).system;
    let early = reassigned.step(EpochEvent::RebuildDone { next_generation: 9 });
    let rebuilt = [
        EpochEvent::HostReply { shard: 1 },
        EpochEvent::RebuildDone { next_generation: 9 },
    ]
    .into_iter()
    .fold(reassigned, |system, event| system.step(event).system);

    assert!(!early.system.serving);
    assert!(rebuilt.serving);
    assert_eq!(rebuilt.owner, 7);
    assert_eq!(
        rebuilt.entry.state,
        DirectoryState::Active {
            shard: 1,
            generation: 0
        }
    );
    assert_eq!(rebuilt.entry.next_generation, 1);
}

#[rstest]
fn test_an_activation_of_an_earlier_epoch_blocks_the_rebuild_until_fenced(
    reassigned_while_activating: EpochSystem,
) {
    let blocked = reassigned_while_activating.step(EpochEvent::RebuildDone { next_generation: 5 });
    let fenced = [
        EpochEvent::HostReply { shard: 2 },
        EpochEvent::RebuildDone { next_generation: 5 },
        EpochEvent::Request { placement: 3 },
        EpochEvent::DeliverActivation,
        EpochEvent::DeliverActivation,
    ]
    .into_iter()
    .fold(reassigned_while_activating, |system, event| {
        system.step(event).system
    });

    assert!(!blocked.system.serving);
    assert!(!fenced.doubled);
    assert_eq!(
        fenced
            .instance
            .map(|instance| (instance.shard, instance.generation)),
        Some((3, 5))
    );
}

#[rstest]
fn test_a_fenced_host_refuses_the_activation_of_the_previous_owner(
    reassigned_while_activating: EpochSystem,
) {
    let refused = [
        EpochEvent::HostReply { shard: 2 },
        EpochEvent::DeliverActivation,
    ]
    .into_iter()
    .fold(reassigned_while_activating, |system, event| {
        system.step(event).system
    });

    assert!(!refused.instance_exists());
}

#[rstest]
fn test_an_activation_of_an_earlier_epoch_that_arrives_needs_its_host_answer(
    reassigned_while_activating: EpochSystem,
) {
    let created = reassigned_while_activating
        .step(EpochEvent::DeliverActivation)
        .system;
    let blocked = created.step(EpochEvent::RebuildDone { next_generation: 5 });
    let rebuilt = [
        EpochEvent::HostReply { shard: 2 },
        EpochEvent::RebuildDone { next_generation: 5 },
    ]
    .into_iter()
    .fold(created, |system, event| system.step(event).system);

    assert!(!blocked.system.serving);
    assert_eq!(
        rebuilt.entry.state,
        DirectoryState::Activating {
            shard: 2,
            generation: 0
        }
    );
}

#[rstest]
fn test_a_removed_host_takes_its_instance_with_it(active: EpochSystem) {
    let replaced = [
        EpochEvent::HostDown { shard: 1, owner: 0 },
        EpochEvent::RebuildDone {
            next_generation: 1 << 32,
        },
        EpochEvent::Request { placement: 2 },
        EpochEvent::DeliverActivation,
    ]
    .into_iter()
    .fold(active, |system, event| system.step(event).system);

    assert!(!replaced.doubled);
    assert_eq!(
        replaced
            .instance
            .map(|instance| (instance.shard, instance.generation)),
        Some((2, 1 << 32))
    );
}

#[rstest]
fn test_released_before_the_answer_is_lost_and_answered_as_nothing(active: EpochSystem) {
    let rebuilt = [
        EpochEvent::Reassign { owner: 7 },
        EpochEvent::HostReleased,
        EpochEvent::HostReply { shard: 1 },
        EpochEvent::RebuildDone { next_generation: 1 },
    ]
    .into_iter()
    .fold(active, |system, event| system.step(event).system);

    assert_eq!(rebuilt.released_in_flight, None);
    assert_eq!(rebuilt.entry.state, DirectoryState::Absent);
}

#[rstest]
fn test_released_after_the_answer_reaches_the_owner_once_it_serves(active: EpochSystem) {
    let answered = [
        EpochEvent::Reassign { owner: 7 },
        EpochEvent::HostReply { shard: 1 },
        EpochEvent::HostReleased,
    ]
    .into_iter()
    .fold(active, |system, event| system.step(event).system);
    let held = answered.step(EpochEvent::DeliverReleased).system;
    let freed = [
        EpochEvent::RebuildDone { next_generation: 9 },
        EpochEvent::DeliverReleased,
    ]
    .into_iter()
    .fold(held, |system, event| system.step(event).system);

    assert_eq!(held.released_in_flight, Some(0));
    assert_eq!(freed.entry.state, DirectoryState::Absent);
    assert_eq!(freed.entry.next_generation, 1);
}

/// An owner that keeps serving after the next epoch was committed moves the instance while the
/// new owner rebuilds: the hosts that have not answered still talk to it, the new owner
/// rebuilds from the instance it created, and what it sends after its host answered creates
/// nothing.
#[rstest]
fn test_a_lame_duck_moves_the_instance_until_its_hosts_answered(active: EpochSystem) {
    let moved = [
        EpochEvent::Reassign { owner: 7 },
        EpochEvent::LameMigrate { to: 2 },
        EpochEvent::HostReleased,
        EpochEvent::LameDeliverReleased,
        EpochEvent::DeliverActivation,
        EpochEvent::HostActivated,
        EpochEvent::LameDeliverActivated,
    ]
    .into_iter()
    .fold(active, |system, event| system.step(event).system);
    let rebuilt = [
        EpochEvent::HostReply { shard: 1 },
        EpochEvent::HostReply { shard: 2 },
        EpochEvent::RebuildDone { next_generation: 9 },
        EpochEvent::LameMigrate { to: 0 },
    ]
    .into_iter()
    .fold(moved, |system, event| system.step(event).system);

    assert_eq!(
        moved.lame.map(|lame| lame.entry.state),
        Some(DirectoryState::Active {
            shard: 2,
            generation: 1
        })
    );
    assert_eq!(
        rebuilt.entry.state,
        DirectoryState::Active {
            shard: 2,
            generation: 1
        }
    );
    assert_eq!(rebuilt.lame, None);
    assert!(!rebuilt.doubled && !rebuilt.misrouted);
}

/// The `Activate` of an earlier owner that reaches a host after the host answered the current
/// owner creates nothing, and the rebuild does not wait for it.
#[rstest]
fn test_a_host_that_answered_refuses_the_lame_duck(active: EpochSystem) {
    let refused = [
        EpochEvent::Reassign { owner: 7 },
        EpochEvent::HostReply { shard: 1 },
        EpochEvent::Deactivate,
        EpochEvent::LameDeactivate,
        EpochEvent::HostReleased,
        EpochEvent::LameRequest { placement: 2 },
    ]
    .into_iter()
    .fold(active, |system, event| system.step(event).system);
    let rebuilt = [
        EpochEvent::RebuildDone { next_generation: 9 },
        EpochEvent::DeliverReleased,
        EpochEvent::Request { placement: 0 },
        EpochEvent::DeliverActivation,
    ]
    .into_iter()
    .fold(refused, |system, event| system.step(event).system);

    assert_eq!(
        refused.lame.map(|lame| lame.entry.state),
        Some(DirectoryState::Deactivating {
            shard: 1,
            generation: 0
        })
    );
    assert!(rebuilt.serving);
    assert!(!rebuilt.doubled);
    assert_eq!(
        rebuilt
            .instance
            .map(|instance| (instance.shard, instance.generation)),
        Some((0, 1))
    );
}

proptest! {
    /// No sequence of membership changes, removed hosts, answers, rebuilds, requests,
    /// migrations, deactivations, host reports, copies of messages and lost messages, and
    /// requests, migrations, deactivations and messages of an earlier owner that keeps serving,
    /// in any order, creates a second instance or sends anything to an instance the entry does
    /// not track.
    #[test]
    fn prop_no_sequence_doubles_or_misroutes_an_instance(
        events in proptest::collection::vec(
            prop_oneof![
                (0u32..3).prop_map(|owner| EpochEvent::Reassign { owner }),
                ((0u32..3), (0u32..3))
                    .prop_map(|(shard, owner)| EpochEvent::HostDown { shard, owner }),
                (0u32..3).prop_map(|shard| EpochEvent::HostReply { shard }),
                (0u64..4).prop_map(|next_generation| EpochEvent::RebuildDone { next_generation }),
                (0u32..3).prop_map(|placement| EpochEvent::Request { placement }),
                (0u32..3).prop_map(|to| EpochEvent::Migrate { to }),
                Just(EpochEvent::Deactivate),
                Just(EpochEvent::DeliverActivation),
                Just(EpochEvent::HostActivated),
                Just(EpochEvent::DeliverActivated),
                Just(EpochEvent::DropActivated),
                Just(EpochEvent::HostReleased),
                Just(EpochEvent::DeliverReleased),
                Just(EpochEvent::DropReleased),
                (0u32..3).prop_map(|placement| EpochEvent::LameRequest { placement }),
                (0u32..3).prop_map(|to| EpochEvent::LameMigrate { to }),
                Just(EpochEvent::LameDeactivate),
                Just(EpochEvent::LameDeliverActivated),
                Just(EpochEvent::LameDeliverReleased),
                Just(EpochEvent::LameApplies),
            ],
            0..128,
        )
    ) {
        let system = events
            .into_iter()
            .fold(EpochSystem::new(), |system, event| system.step(event).system);

        prop_assert!(!system.doubled);
        prop_assert!(!system.misrouted);
    }
}
