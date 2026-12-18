use rstest::{fixture, rstest};

use super::{DirectoryEffect, DirectoryEntry, DirectoryEvent, DirectoryState};

#[fixture]
fn entry() -> DirectoryEntry {
    DirectoryEntry::new()
}

/// An entry whose instance `0` runs on shard `1`.
#[fixture]
fn active(entry: DirectoryEntry) -> DirectoryEntry {
    [
        DirectoryEvent::Request { placement: 1 },
        DirectoryEvent::Activated { generation: 0 },
    ]
    .into_iter()
    .fold(entry, |entry, event| entry.step(event).entry)
}

#[rstest]
fn test_a_request_places_a_new_instance(entry: DirectoryEntry) {
    let step = entry.step(DirectoryEvent::Request { placement: 3 });

    assert_eq!(
        step.effect,
        DirectoryEffect::Activate {
            shard: 3,
            generation: 0
        }
    );
    assert_eq!(
        step.entry.state,
        DirectoryState::Activating {
            shard: 3,
            generation: 0
        }
    );
}

#[rstest]
fn test_a_request_goes_to_the_active_instance(active: DirectoryEntry) {
    let step = active.step(DirectoryEvent::Request { placement: 2 });

    assert_eq!(
        step.effect,
        DirectoryEffect::Route {
            shard: 1,
            generation: 0
        }
    );
    assert_eq!(step.entry, active);
}

#[rstest]
fn test_a_migration_starts_the_next_instance_only_after_release(active: DirectoryEntry) {
    let migrating = active.step(DirectoryEvent::Migrate { to: 2 });
    let waiting = migrating
        .entry
        .step(DirectoryEvent::Request { placement: 3 });
    let released = waiting
        .entry
        .step(DirectoryEvent::Released { generation: 0 });

    assert_eq!(
        migrating.effect,
        DirectoryEffect::Stop {
            shard: 1,
            generation: 0
        }
    );
    assert_eq!(waiting.effect, DirectoryEffect::Wait);
    assert_eq!(
        released.effect,
        DirectoryEffect::Activate {
            shard: 2,
            generation: 1
        }
    );
}

#[rstest]
#[case::same_shard(DirectoryEvent::Migrate { to: 1 })]
#[case::stale_release(DirectoryEvent::Released { generation: 7 })]
#[case::stale_activation(DirectoryEvent::Activated { generation: 7 })]
fn test_an_event_that_does_not_apply_changes_nothing(
    active: DirectoryEntry,
    #[case] event: DirectoryEvent,
) {
    let step = active.step(event);

    assert_eq!(step.effect, DirectoryEffect::None);
    assert_eq!(step.entry, active);
}

#[rstest]
fn test_a_deactivated_entry_hands_waiters_back(active: DirectoryEntry) {
    let released = [
        DirectoryEvent::Deactivate,
        DirectoryEvent::Request { placement: 1 },
    ]
    .into_iter()
    .fold(active, |entry, event| entry.step(event).entry)
    .step(DirectoryEvent::Released { generation: 0 });

    assert_eq!(released.effect, DirectoryEffect::RetryWaiters);
    assert_eq!(released.entry.state, DirectoryState::Absent);
}
