use proptest::prelude::*;
use rstest::{fixture, rstest};

use super::{DeliveryEvent, DeliverySystem, DirectoryState, Transit};

#[fixture]
fn system() -> DeliverySystem {
    DeliverySystem::new()
}

/// Instance `0` runs on shard `1` and accepted messages `0` and `1` without handling them.
#[fixture]
fn busy(system: DeliverySystem) -> DeliverySystem {
    [
        DeliveryEvent::Send { placement: 1 },
        DeliveryEvent::HostActivated,
        DeliveryEvent::Arrive,
        DeliveryEvent::Send { placement: 1 },
        DeliveryEvent::Arrive,
    ]
    .into_iter()
    .fold(system, |system, event| system.step(event).system)
}

#[rstest]
fn test_a_migrating_instance_handles_what_it_accepted_first(busy: DeliverySystem) {
    let migrated = [
        DeliveryEvent::Migrate { to: 2 },
        DeliveryEvent::HostReleased,
        DeliveryEvent::Send { placement: 3 },
        DeliveryEvent::Handle,
        DeliveryEvent::Handle,
        DeliveryEvent::HostReleased,
        DeliveryEvent::DeliverReleased,
        DeliveryEvent::HostActivated,
        DeliveryEvent::Arrive,
        DeliveryEvent::Handle,
    ]
    .into_iter()
    .fold(busy, |system, event| system.step(event).system);

    assert_eq!(
        migrated.entry.state,
        DirectoryState::Active {
            shard: 2,
            generation: 1
        }
    );
    assert_eq!(migrated.next_to_handle, 3);
    assert!(!migrated.delivery.lost);
    assert!(!migrated.delivery.out_of_order);
}

#[rstest]
fn test_a_stopping_instance_hands_new_messages_back(busy: DeliverySystem) {
    let bounced = [
        DeliveryEvent::Send { placement: 1 },
        DeliveryEvent::Deactivate,
        DeliveryEvent::Arrive,
    ]
    .into_iter()
    .fold(busy, |system, event| system.step(event).system);

    assert_eq!(bounced.transit, Transit::AtSender);
    assert_eq!(bounced.next_to_send, 2);
}

proptest! {
    /// No sequence of sends, arrivals, handling, migrations, deactivations and host reports,
    /// in any order, starts a second instance, misroutes, loses a message or handles one out
    /// of order.
    #[test]
    fn prop_messages_are_handled_once_and_in_order(
        events in proptest::collection::vec(
            prop_oneof![
                (0u32..3).prop_map(|placement| DeliveryEvent::Send { placement }),
                Just(DeliveryEvent::Arrive),
                Just(DeliveryEvent::Handle),
                (0u32..3).prop_map(|to| DeliveryEvent::Migrate { to }),
                Just(DeliveryEvent::Deactivate),
                Just(DeliveryEvent::HostActivated),
                Just(DeliveryEvent::HostReleased),
                Just(DeliveryEvent::DeliverReleased),
            ],
            0..96,
        )
    ) {
        let system = events
            .into_iter()
            .fold(DeliverySystem::new(), |system, event| system.step(event).system);

        prop_assert!(!system.routing.doubled);
        prop_assert!(!system.routing.misrouted);
        prop_assert!(!system.delivery.lost);
        prop_assert!(!system.delivery.out_of_order);
    }
}
