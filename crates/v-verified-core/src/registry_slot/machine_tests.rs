use rstest::{fixture, rstest};

use super::{SlotEffect, SlotEvent, SlotMachine, SlotState};

#[fixture]
fn machine() -> SlotMachine {
    SlotMachine::new()
}

#[rstest]
fn test_activation_coalesces_concurrent_requests(machine: SlotMachine) {
    let s1 = machine.step(SlotEvent::Request {
        active_is_terminal: false,
    });
    assert_eq!(s1.effect, SlotEffect::StartActivation { generation: 0 });
    assert_eq!(
        s1.machine.state,
        SlotState::Activating {
            generation: 0,
            waiters: 1
        }
    );

    let s2 = s1.machine.step(SlotEvent::Request {
        active_is_terminal: false,
    });
    assert_eq!(s2.effect, SlotEffect::EnqueueWaiter { generation: 0 });
    assert_eq!(
        s2.machine.state,
        SlotState::Activating {
            generation: 0,
            waiters: 2
        }
    );

    // GC removal while activating must be ignored!
    let s3 = s2.machine.step(SlotEvent::RemoveIfStopped {
        active_is_terminal: true,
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
fn test_stale_completion_ignored_and_reactivation_increments_generation(machine: SlotMachine) {
    let s1 = machine.step(SlotEvent::Request {
        active_is_terminal: false,
    });
    let s2 = s1
        .machine
        .step(SlotEvent::ActivationSucceeded { generation: 0 });

    // Stale failure for generation 0 is ignored now that it is Active
    let s3 = s2
        .machine
        .step(SlotEvent::ActivationFailed { generation: 0 });
    assert_eq!(s3.effect, SlotEffect::None);
    assert_eq!(s3.machine, s2.machine);

    // Request when terminal starts generation 1
    let s4 = s3.machine.step(SlotEvent::Request {
        active_is_terminal: true,
    });
    assert_eq!(s4.effect, SlotEffect::StartActivation { generation: 1 });
    assert_eq!(s4.machine.next_generation, 2);
}
