use proptest::prelude::*;
use rstest::{fixture, rstest};

use super::{SharedEvent, SharedMailboxSystem};

#[fixture]
fn system() -> SharedMailboxSystem {
    SharedMailboxSystem::new()
}

/// Two senders each sent one message, both accepted by instance `0` on shard `1`.
#[fixture]
fn busy(system: SharedMailboxSystem) -> SharedMailboxSystem {
    [
        SharedEvent::Produce,
        SharedEvent::Produce,
        SharedEvent::Send { placement: 1 },
        SharedEvent::HostActivated,
        SharedEvent::Send { placement: 1 },
        SharedEvent::Arrive,
        SharedEvent::Arrive,
    ]
    .into_iter()
    .fold(system, |system, event| system.step(event).system)
}

#[rstest]
fn test_messages_on_their_way_to_the_old_instance_come_back(busy: SharedMailboxSystem) {
    let moved = [
        SharedEvent::Produce,
        SharedEvent::Send { placement: 1 },
        SharedEvent::Migrate { to: 2 },
        SharedEvent::Handle,
        SharedEvent::Handle,
        SharedEvent::HostReleased,
        SharedEvent::DeliverReleased,
        SharedEvent::ArriveStale,
    ]
    .into_iter()
    .fold(busy, |system, event| system.step(event).system);

    assert_eq!(moved.in_flight.at_senders, 1);
    assert_eq!(moved.handled, 2);
    assert!(!moved.delivery.lost);
}

proptest! {
    /// No sequence of messages from any number of senders, migrations, deactivations and
    /// host reports, in any order, starts a second instance, misroutes, loses a message or
    /// handles one out of the order the mailbox accepted it in.
    #[test]
    fn prop_messages_are_handled_in_the_order_they_were_accepted(
        events in proptest::collection::vec(
            prop_oneof![
                Just(SharedEvent::Produce),
                (0u32..3).prop_map(|placement| SharedEvent::Send { placement }),
                Just(SharedEvent::Arrive),
                Just(SharedEvent::ArriveStale),
                Just(SharedEvent::Handle),
                (0u32..3).prop_map(|to| SharedEvent::Migrate { to }),
                Just(SharedEvent::Deactivate),
                Just(SharedEvent::HostActivated),
                Just(SharedEvent::HostReleased),
                Just(SharedEvent::DeliverReleased),
            ],
            0..128,
        )
    ) {
        let system = events
            .into_iter()
            .fold(SharedMailboxSystem::new(), |system, event| system.step(event).system);

        prop_assert!(!system.routing.doubled);
        prop_assert!(!system.routing.misrouted);
        prop_assert!(!system.delivery.lost);
        prop_assert!(!system.delivery.out_of_order);
    }
}
