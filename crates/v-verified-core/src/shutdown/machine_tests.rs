use rstest::{fixture, rstest};

use super::{ShutdownAction, ShutdownMachine, ShutdownPhase};

#[fixture]
fn machine() -> ShutdownMachine {
    ShutdownMachine::new()
}

#[rstest]
fn test_shutdown_machine_strict_order(machine: ShutdownMachine) {
    let s1 = machine.step(false);
    assert_eq!(s1.action, ShutdownAction::GracefulStopActors);

    let s2 = s1.machine.step(false);
    assert_eq!(s2.action, ShutdownAction::GracefulStopExecutors);

    let s3 = s2.machine.step(true);
    assert_eq!(s3.action, ShutdownAction::CancelRuntime);

    let s4 = s3.machine.step(false);
    assert_eq!(s4.action, ShutdownAction::WaitActors);

    let s5 = s4.machine.step(false);
    assert_eq!(s5.action, ShutdownAction::WaitExecutors);

    let s6 = s5.machine.step(true);
    assert_eq!(s6.machine.phase, ShutdownPhase::Done);
    assert_eq!(s6.action, ShutdownAction::Finish { failed_phases: 2 });
}
