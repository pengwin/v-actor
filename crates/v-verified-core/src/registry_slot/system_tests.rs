use proptest::prelude::*;
use rstest::{fixture, rstest};

use crate::lifecycle::{InstancePhase, LifecycleEvent};

use super::{SlotState, SlotSystem, SystemEvent};

#[fixture]
fn system() -> SlotSystem {
    SlotSystem::new()
}

/// A slot whose instance of generation `0` is active and started.
#[fixture]
fn started(system: SlotSystem) -> SlotSystem {
    [
        SystemEvent::Request,
        SystemEvent::Attach { generation: 0 },
        SystemEvent::Lifecycle(LifecycleEvent::Start),
        SystemEvent::ActivationSucceeded { generation: 0 },
    ]
    .into_iter()
    .fold(system, SlotSystem::step)
}

#[rstest]
#[case::stop(LifecycleEvent::Stop)]
#[case::graceful(LifecycleEvent::GracefulShutdown)]
fn test_a_stopping_instance_is_not_replaced(started: SlotSystem, #[case] stop: LifecycleEvent) {
    let stopping = started.step(SystemEvent::Lifecycle(stop));
    let requested = stopping.step(SystemEvent::Request);

    assert_eq!(requested.phase(), InstancePhase::Stopping);
    assert_eq!(requested.machine.state, SlotState::Active { generation: 0 });
    assert_eq!(requested.instance, stopping.instance);
    assert!(!requested.leaked);
}

#[rstest]
fn test_a_stopping_instance_is_not_collected(started: SlotSystem) {
    let removed = started
        .step(SystemEvent::Lifecycle(LifecycleEvent::Stop))
        .step(SystemEvent::RemoveIfStopped);

    assert_eq!(removed.machine.state, SlotState::Active { generation: 0 });
    assert!(removed.instance.is_some());
}

#[rstest]
#[case::finished(LifecycleEvent::Finish)]
#[case::context_dropped(LifecycleEvent::DropContext)]
fn test_a_released_instance_is_replaced(started: SlotSystem, #[case] release: LifecycleEvent) {
    let requested = started
        .step(SystemEvent::Lifecycle(LifecycleEvent::Stop))
        .step(SystemEvent::Lifecycle(release))
        .step(SystemEvent::Request);

    assert_eq!(
        requested.machine.state,
        SlotState::Activating {
            generation: 1,
            waiters: 1,
            attached: false
        }
    );
    assert_eq!(requested.instance, None);
    assert!(!requested.leaked);
}

#[rstest]
fn test_a_failed_activation_stops_and_keeps_its_instance(system: SlotSystem) {
    let failed = [
        SystemEvent::Request,
        SystemEvent::Attach { generation: 0 },
        SystemEvent::ActivationFailed { generation: 0 },
        SystemEvent::Request,
    ]
    .into_iter()
    .fold(system, SlotSystem::step);

    assert_eq!(failed.phase(), InstancePhase::Stopping);
    assert_eq!(failed.machine.state, SlotState::Active { generation: 0 });
    assert!(!failed.leaked);
}

#[rstest]
fn test_an_abandoned_activation_keeps_its_instance(system: SlotSystem) {
    let abandoned = [
        SystemEvent::Request,
        SystemEvent::Attach { generation: 0 },
        SystemEvent::ActivationAbandoned { generation: 0 },
        SystemEvent::Request,
    ]
    .into_iter()
    .fold(system, SlotSystem::step);

    assert_eq!(abandoned.phase(), InstancePhase::Live);
    assert_eq!(abandoned.machine.state, SlotState::Active { generation: 0 });
    assert!(!abandoned.leaked);
}

proptest! {
    /// No sequence of events makes the slot let go of an instance that still exists.
    #[test]
    fn prop_no_instance_is_ever_leaked(
        events in proptest::collection::vec(
            prop_oneof![
                Just(SystemEvent::Request),
                (0u64..4).prop_map(|generation| SystemEvent::Attach { generation }),
                (0u64..4).prop_map(|generation| SystemEvent::ActivationSucceeded { generation }),
                (0u64..4).prop_map(|generation| SystemEvent::ActivationFailed { generation }),
                (0u64..4).prop_map(|generation| SystemEvent::ActivationAbandoned { generation }),
                Just(SystemEvent::RemoveIfStopped),
                Just(SystemEvent::Lifecycle(LifecycleEvent::Start)),
                Just(SystemEvent::Lifecycle(LifecycleEvent::GracefulShutdown)),
                Just(SystemEvent::Lifecycle(LifecycleEvent::Stop)),
                Just(SystemEvent::Lifecycle(LifecycleEvent::Finish)),
                Just(SystemEvent::Lifecycle(LifecycleEvent::DropContext)),
            ],
            0..64,
        )
    ) {
        let end = events.into_iter().fold(SlotSystem::new(), |system, event| {
            let next = system.step(event);
            assert!(!next.leaked, "leaked by {event:?} from {system:?}");
            next
        });
        prop_assert!(!end.leaked);
    }
}
