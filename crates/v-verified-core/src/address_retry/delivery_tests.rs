use rstest::{fixture, rstest};

use crate::lifecycle::{ActorLifecycleState, SendRejectReason};

use super::{DeliveryEffect, DeliveryError, DeliveryState, LocalDeliveryMachine};

#[fixture]
fn machine() -> LocalDeliveryMachine {
    LocalDeliveryMachine::new()
}

#[fixture]
fn graceful_stop_error() -> DeliveryError {
    DeliveryError::RetryableStopped {
        reason: SendRejectReason::GracefulCancellationRequested,
        has_payload: true,
    }
}

#[rstest]
fn test_second_error_never_retries_again(
    machine: LocalDeliveryMachine,
    graceful_stop_error: DeliveryError,
) {
    let s1 = machine.on_error(graceful_stop_error, ActorLifecycleState::GracefullyStopped);
    assert_eq!(s1.machine.state, DeliveryState::RetryAttempt);
    assert_eq!(s1.effect, DeliveryEffect::WaitForFinishThenRetry);

    let s2 = s1
        .machine
        .on_error(graceful_stop_error, ActorLifecycleState::GracefullyStopped);

    assert_eq!(s2.machine.state, DeliveryState::Done);
    assert_eq!(s2.effect, DeliveryEffect::Fail);
}

#[rstest]
fn test_terminal_actor_retries_without_waiting(
    machine: LocalDeliveryMachine,
    graceful_stop_error: DeliveryError,
) {
    let step = machine.on_error(graceful_stop_error, ActorLifecycleState::Finished);

    assert_eq!(step.machine.state, DeliveryState::RetryAttempt);
    assert_eq!(step.effect, DeliveryEffect::RetryImmediately);
}

#[rstest]
#[case(
    DeliveryError::RetryableStopped {
        reason: SendRejectReason::ContextDropped,
        has_payload: false,
    },
    ActorLifecycleState::ContextDropped
)]
#[case(DeliveryError::NonRetryable, ActorLifecycleState::Started)]
fn test_missing_payload_or_non_retryable_error_fails(
    machine: LocalDeliveryMachine,
    #[case] error: DeliveryError,
    #[case] state: ActorLifecycleState,
) {
    assert_eq!(machine.on_error(error, state).effect, DeliveryEffect::Fail);
}
