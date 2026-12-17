use rstest::{fixture, rstest};

use crate::lifecycle::InstancePhase;

use super::{SlotEffect, SlotEvent, SlotMachine, SlotState};

#[fixture]
fn machine() -> SlotMachine {
    SlotMachine::new()
}

/// A slot whose activation `0` is in flight with one waiter.
#[fixture]
fn activating(machine: SlotMachine) -> SlotMachine {
    machine
        .step(SlotEvent::Request {
            active: InstancePhase::Released,
        })
        .machine
}

/// A slot whose activation `0` is in flight and whose instance already exists.
#[fixture]
fn attached(activating: SlotMachine) -> SlotMachine {
    activating
        .step(SlotEvent::InstanceAttached { generation: 0 })
        .machine
}

/// A slot with the active instance of generation `0`.
#[fixture]
fn active(attached: SlotMachine) -> SlotMachine {
    attached
        .step(SlotEvent::ActivationSucceeded { generation: 0 })
        .machine
}

#[rstest]
fn test_activation_coalesces_concurrent_requests(machine: SlotMachine) {
    let s1 = machine.step(SlotEvent::Request {
        active: InstancePhase::Released,
    });
    assert_eq!(s1.effect, SlotEffect::StartActivation { generation: 0 });

    let s2 = s1.machine.step(SlotEvent::Request {
        active: InstancePhase::Released,
    });
    assert_eq!(s2.effect, SlotEffect::EnqueueWaiter { generation: 0 });
    assert_eq!(
        s2.machine.state,
        SlotState::Activating {
            generation: 0,
            waiters: 2,
            attached: false
        }
    );

    // GC removal while activating must be ignored!
    let s3 = s2.machine.step(SlotEvent::RemoveIfStopped {
        active: InstancePhase::Released,
    });
    assert_eq!(s3.effect, SlotEffect::None);
    assert_eq!(s3.machine, s2.machine);

    let s4 = s3
        .machine
        .step(SlotEvent::ActivationSucceeded { generation: 0 });
    assert_eq!(
        s4.effect,
        SlotEffect::PublishAndWake {
            generation: 0,
            waiters: 2
        }
    );
    assert_eq!(s4.machine.state, SlotState::Active { generation: 0 });
}

#[rstest]
fn test_stale_completion_ignored(active: SlotMachine) {
    let failed = active.step(SlotEvent::ActivationFailed { generation: 0 });
    assert_eq!(failed.effect, SlotEffect::None);
    assert_eq!(failed.machine, active);

    let abandoned = active.step(SlotEvent::ActivationAbandoned { generation: 0 });
    assert_eq!(abandoned.effect, SlotEffect::None);
    assert_eq!(abandoned.machine, active);
}

#[rstest]
#[case::live(InstancePhase::Live, SlotEffect::ReturnActive { generation: 0 }, 1)]
#[case::stopping(InstancePhase::Stopping, SlotEffect::AwaitRelease { generation: 0 }, 1)]
#[case::released(InstancePhase::Released, SlotEffect::StartActivation { generation: 1 }, 2)]
fn test_request_on_active_follows_the_instance_phase(
    active: SlotMachine,
    #[case] phase: InstancePhase,
    #[case] effect: SlotEffect,
    #[case] next_generation: u64,
) {
    let step = active.step(SlotEvent::Request { active: phase });
    assert_eq!(step.effect, effect);
    assert_eq!(step.machine.next_generation, next_generation);
}

#[rstest]
#[case::live(InstancePhase::Live, SlotEffect::None)]
#[case::stopping(InstancePhase::Stopping, SlotEffect::None)]
#[case::released(InstancePhase::Released, SlotEffect::RemoveFromIndex { generation: 0 })]
fn test_only_a_released_instance_is_removed(
    active: SlotMachine,
    #[case] phase: InstancePhase,
    #[case] effect: SlotEffect,
) {
    let step = active.step(SlotEvent::RemoveIfStopped { active: phase });
    assert_eq!(step.effect, effect);
}

#[rstest]
fn test_failure_before_the_instance_exists_frees_the_slot(activating: SlotMachine) {
    let step = activating.step(SlotEvent::ActivationFailed { generation: 0 });
    assert_eq!(
        step.effect,
        SlotEffect::FailWaiters {
            generation: 0,
            waiters: 1
        }
    );
    assert_eq!(step.machine.state, SlotState::Absent);
}

#[rstest]
fn test_failure_after_the_instance_exists_keeps_tracking_it(attached: SlotMachine) {
    let step = attached.step(SlotEvent::ActivationFailed { generation: 0 });
    assert_eq!(
        step.effect,
        SlotEffect::StopAndFailWaiters {
            generation: 0,
            waiters: 1
        }
    );
    assert_eq!(step.machine.state, SlotState::Active { generation: 0 });
}

#[rstest]
fn test_abandoned_activation_publishes_its_instance(attached: SlotMachine) {
    let step = attached.step(SlotEvent::ActivationAbandoned { generation: 0 });
    assert_eq!(
        step.effect,
        SlotEffect::PublishAndWake {
            generation: 0,
            waiters: 1
        }
    );
    assert_eq!(step.machine.state, SlotState::Active { generation: 0 });
}

#[rstest]
fn test_abandoned_activation_without_an_instance_frees_the_slot(activating: SlotMachine) {
    let step = activating.step(SlotEvent::ActivationAbandoned { generation: 0 });
    assert_eq!(
        step.effect,
        SlotEffect::FailWaiters {
            generation: 0,
            waiters: 1
        }
    );
    assert_eq!(step.machine.state, SlotState::Absent);
}

#[rstest]
fn test_attach_of_a_stale_generation_is_ignored(activating: SlotMachine) {
    let step = activating.step(SlotEvent::InstanceAttached { generation: 7 });
    assert_eq!(step.effect, SlotEffect::None);
    assert_eq!(step.machine, activating);
}
