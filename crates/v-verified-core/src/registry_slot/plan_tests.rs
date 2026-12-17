use rstest::{fixture, rstest};

use crate::lifecycle::InstancePhase;

use super::{
    DriverEvent, IndexAction, InstanceAction, Reply, SlotMachine, SlotPlan, SlotState, WaiterAction,
};

#[fixture]
fn machine() -> SlotMachine {
    SlotMachine::new()
}

/// An activation of generation `0` in flight, without an instance.
#[fixture]
fn activating(machine: SlotMachine) -> SlotMachine {
    machine
        .plan(DriverEvent::Request {
            active: InstancePhase::Released,
        })
        .machine
}

/// An activation of generation `0` in flight whose instance is tracked.
#[fixture]
fn attached(activating: SlotMachine) -> SlotMachine {
    activating
        .plan(DriverEvent::Attach { generation: 0 })
        .machine
}

/// A slot whose instance of generation `0` is active.
#[fixture]
fn active(attached: SlotMachine) -> SlotMachine {
    attached
        .plan(DriverEvent::Succeeded {
            generation: 0,
            brings_instance: false,
        })
        .machine
}

#[rstest]
fn test_first_request_activates_and_unpublishes(machine: SlotMachine) {
    let plan = machine.plan(DriverEvent::Request {
        active: InstancePhase::Released,
    });

    assert_eq!(plan.reply, Reply::Activate { generation: 0 });
    assert_eq!(plan.instance, InstanceAction::Forget);
    assert_eq!(plan.index, IndexAction::Unpublish);
    assert!(!plan.drop_slot);
}

#[rstest]
fn test_request_during_activation_waits(activating: SlotMachine) {
    let plan = activating.plan(DriverEvent::Request {
        active: InstancePhase::Released,
    });

    assert_eq!(plan.reply, Reply::Wait);
    assert_eq!(plan.waiters, WaiterAction::Enqueue);
    assert_eq!(plan.instance, InstanceAction::Keep);
}

#[rstest]
#[case::live(
    InstancePhase::Live,
    Reply::Active,
    IndexAction::Keep,
    InstanceAction::Keep
)]
#[case::stopping(
    InstancePhase::Stopping,
    Reply::AwaitRelease,
    IndexAction::Unpublish,
    InstanceAction::Keep
)]
#[case::released(
    InstancePhase::Released,
    Reply::Activate { generation: 1 },
    IndexAction::Unpublish,
    InstanceAction::Forget
)]
fn test_request_for_an_active_slot(
    active: SlotMachine,
    #[case] phase: InstancePhase,
    #[case] reply: Reply,
    #[case] index: IndexAction,
    #[case] instance: InstanceAction,
) {
    let plan = active.plan(DriverEvent::Request { active: phase });

    assert_eq!(plan.reply, reply);
    assert_eq!(plan.index, index);
    assert_eq!(plan.instance, instance);
}

#[rstest]
fn test_attach_adopts_only_once(activating: SlotMachine, attached: SlotMachine) {
    let first = activating.plan(DriverEvent::Attach { generation: 0 });
    let second = attached.plan(DriverEvent::Attach { generation: 0 });
    let stale = activating.plan(DriverEvent::Attach { generation: 7 });

    assert_eq!(first.instance, InstanceAction::Adopt);
    assert_eq!(second.instance, InstanceAction::Keep);
    assert_eq!(stale.instance, InstanceAction::Keep);
}

#[rstest]
#[case::attached_earlier(true, false, InstanceAction::Keep)]
#[case::attached_and_brought(true, true, InstanceAction::Keep)]
#[case::brought_with_result(false, true, InstanceAction::Adopt)]
fn test_success_publishes_the_instance(
    activating: SlotMachine,
    attached: SlotMachine,
    #[case] was_attached: bool,
    #[case] brings_instance: bool,
    #[case] instance: InstanceAction,
) {
    let machine = if was_attached { attached } else { activating };
    let plan = machine.plan(DriverEvent::Succeeded {
        generation: 0,
        brings_instance,
    });

    assert_eq!(plan.machine.state, SlotState::Active { generation: 0 });
    assert_eq!(plan.reply, Reply::Active);
    assert_eq!(plan.instance, instance);
    assert_eq!(plan.index, IndexAction::Publish);
    assert_eq!(plan.waiters, WaiterAction::WakeWithInstance);
}

#[rstest]
fn test_success_without_an_instance_is_a_failure(activating: SlotMachine) {
    let succeeded = activating.plan(DriverEvent::Succeeded {
        generation: 0,
        brings_instance: false,
    });
    let failed = activating.plan(DriverEvent::Failed { generation: 0 });

    assert_eq!(succeeded, failed);
    assert_eq!(failed.machine.state, SlotState::Absent);
    assert_eq!(failed.waiters, WaiterAction::WakeEmpty);
    assert!(failed.drop_slot);
}

#[rstest]
fn test_failure_stops_an_attached_instance_and_keeps_the_slot(attached: SlotMachine) {
    let plan = attached.plan(DriverEvent::Failed { generation: 0 });

    assert_eq!(plan.machine.state, SlotState::Active { generation: 0 });
    assert!(plan.stop_instance);
    assert_eq!(plan.instance, InstanceAction::Keep);
    assert_eq!(plan.waiters, WaiterAction::WakeEmpty);
    assert!(!plan.drop_slot);
}

#[rstest]
fn test_abandoning_an_attached_activation_publishes_its_instance(attached: SlotMachine) {
    let plan = attached.plan(DriverEvent::Abandoned { generation: 0 });

    assert_eq!(plan.machine.state, SlotState::Active { generation: 0 });
    assert_eq!(plan.index, IndexAction::Publish);
    assert_eq!(plan.waiters, WaiterAction::WakeWithInstance);
    assert!(!plan.stop_instance);
}

#[rstest]
fn test_abandoning_an_activation_without_instance_clears_the_slot(activating: SlotMachine) {
    let plan = activating.plan(DriverEvent::Abandoned { generation: 0 });

    assert_eq!(plan.machine.state, SlotState::Absent);
    assert_eq!(plan.waiters, WaiterAction::WakeEmpty);
    assert!(plan.drop_slot);
}

#[rstest]
#[case::live(InstancePhase::Live, false)]
#[case::stopping(InstancePhase::Stopping, false)]
#[case::released(InstancePhase::Released, true)]
fn test_only_a_released_instance_is_removed(
    active: SlotMachine,
    #[case] phase: InstancePhase,
    #[case] removed: bool,
) {
    let plan = active.plan(DriverEvent::RemoveIfStopped { active: phase });

    assert_eq!(plan.instance == InstanceAction::Forget, removed);
    assert_eq!(plan.drop_slot, removed);
    assert_eq!(plan.index == IndexAction::Unpublish, removed);
}

#[rstest]
#[case::attach(DriverEvent::Attach { generation: 9 })]
#[case::succeeded(DriverEvent::Succeeded { generation: 9, brings_instance: true })]
#[case::failed(DriverEvent::Failed { generation: 9 })]
#[case::abandoned(DriverEvent::Abandoned { generation: 9 })]
fn test_events_of_another_generation_change_nothing(
    activating: SlotMachine,
    attached: SlotMachine,
    active: SlotMachine,
    #[case] event: DriverEvent,
) {
    for machine in [activating, attached, active] {
        assert_eq!(machine.plan(event), SlotPlan::quiet(machine));
    }
}
