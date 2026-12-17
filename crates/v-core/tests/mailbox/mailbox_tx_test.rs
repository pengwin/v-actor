use std::time::Duration;

use futures_lite::FutureExt;
use tokio::time::sleep;

use rstest::{fixture, rstest};

use test_log::test;

use googletest::prelude::{assert_that, eq};

use v_core::actor::ActorParameters;
use v_core::context::ActorWithContext;
use v_core::mailbox::MailboxSenderError;
use v_core::mailbox::new_mailbox;

use v_core::runtime::Runtime;

use crate::actors::test_actor::TestActor;
use crate::actors::test_actor::TestMessage;
use crate::actors::test_actor::TestVirtualActor;

#[fixture]
fn runtime() -> Runtime {
    Runtime::default()
}

#[rstest]
#[test(tokio::test)]
async fn should_not_send_messages_if_actor_context_canceled(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let actor_ctx = TestActor::new_ctx(&42, &ActorParameters::default(), &runtime_ref);
    let weak_ctx = actor_ctx.downgrade();

    let (tx, rx) = new_mailbox::<TestVirtualActor>(10);

    // act
    actor_ctx.stop();

    let res = tx
        .send_message(TestMessage { value: 1 }.into(), None, &weak_ctx)
        .or(async {
            sleep(Duration::from_millis(100)).await;
            panic!("Timeout")
        })
        .await;

    // assert
    match res {
        Err(e) => match e.error {
            MailboxSenderError::SendingCancelled => {}
            _ => panic!("Expected `SendingCancelled` error. Got: {:?}", e.error),
        },
        _ => panic!("Expected `SendingCancelled` error. Got: {res:?}"),
    }

    // cleanup
    drop(tx);
    drop(rx);

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_not_send_messages_if_runtime_ref_canceled(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let actor_ctx = TestActor::new_ctx(&42, &ActorParameters::default(), &runtime_ref);
    let weak_ctx = actor_ctx.downgrade();

    let (tx, rx) = new_mailbox::<TestVirtualActor>(10);

    // act
    drop(runtime); // drop runtime handle to cancel context

    let res = tx
        .send_message(TestMessage { value: 1 }.into(), None, &weak_ctx)
        .or(async {
            sleep(Duration::from_millis(100)).await;
            panic!("Timeout")
        })
        .await;

    // assert
    match res {
        Err(e) => match e.error {
            MailboxSenderError::SendingCancelled => {}
            _ => panic!("Expected `SendingCancelled` error. Got: {:?}", e.error),
        },
        _ => panic!("Expected `SendingCancelled` error. Got: {res:?}"),
    }

    // cleanup
    drop(tx);
    drop(rx);

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_not_send_messages_if_actor_ctx_dropped(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let actor_ctx = TestActor::new_ctx(&42, &ActorParameters::default(), &runtime_ref);
    let weak_ctx = actor_ctx.downgrade();

    let (tx, rx) = new_mailbox::<TestVirtualActor>(10);

    // act
    drop(actor_ctx);

    let res = tx
        .send_message(TestMessage { value: 1 }.into(), None, &weak_ctx)
        .or(async {
            sleep(Duration::from_millis(100)).await;
            panic!("Timeout")
        })
        .await;

    // assert
    match res {
        Err(e) => match e.error {
            MailboxSenderError::ActorStopped(reason) => {
                assert_that!(
                    reason,
                    eq(&v_core::mailbox::ActorStoppedReasons::ActorContextDropped)
                );
            }
            _ => panic!("Expected `ActorContextDropped` error. Got: {:?}", e.error),
        },
        _ => panic!("Expected `ActorStopped` error. Got: {res:?}"),
    }

    // cleanup
    drop(rx);
    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_not_send_messages_if_graceful_cancellation_requested(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let actor_ctx = TestActor::new_ctx(&42, &ActorParameters::default(), &runtime_ref);
    let weak_ctx = actor_ctx.downgrade();

    let (tx, rx) = new_mailbox::<TestVirtualActor>(10);

    // act
    actor_ctx.graceful_shutdown();

    let res = tx
        .send_message(TestMessage { value: 1 }.into(), None, &weak_ctx)
        .or(async {
            sleep(Duration::from_millis(100)).await;
            panic!("Timeout")
        })
        .await;

    // assert
    match res {
        Err(e) => match e.error {
            MailboxSenderError::ActorStopped(reason) => {
                assert_that!(
                    reason,
                    eq(&v_core::mailbox::ActorStoppedReasons::GracefulCancellationRequested)
                );
            }
            _ => panic!("Expected `ActorStopped` error. Got: {:?}", e.error),
        },
        _ => panic!("Expected `ActorStopped` error. Got: {res:?}"),
    }

    // cleanup
    drop(rx);
    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn should_not_panic_on_zero_mailbox_size(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    let runtime_ref = runtime.weak();
    let actor_ctx = TestActor::new_ctx(&7, &ActorParameters::default(), &runtime_ref);
    let weak_ctx = actor_ctx.downgrade();

    // Zero size must be clamped to >= 1 instead of panicking inside Tokio's mpsc::channel(0).
    let (tx, mut rx) = new_mailbox::<TestVirtualActor>(0);
    tx.send_message(TestMessage { value: 99 }.into(), None, &weak_ctx)
        .await
        .map_err(|e| format!("send failed: {:?}", e.error))?;

    let received = rx.recv(&actor_ctx).await;
    assert!(received.is_some());
    Ok(())
}

/// A send that waits for room in a full mailbox must hand the message back when the actor
/// starts a graceful shutdown: the sender retries it with the next instance.
#[rstest]
#[test(tokio::test)]
async fn should_return_the_message_when_graceful_shutdown_interrupts_a_waiting_send(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange: a mailbox with room for one message, already full
    let runtime_ref = runtime.weak();
    let actor_ctx = TestActor::new_ctx(&42, &ActorParameters::default(), &runtime_ref);
    let weak_ctx = actor_ctx.downgrade();
    let (tx, rx) = new_mailbox::<TestVirtualActor>(1);
    tx.send_message(TestMessage { value: 1 }.into(), None, &weak_ctx)
        .await
        .map_err(|e| e.error)?;

    // act: the second send waits for room, then the actor shuts down gracefully
    let res = tx
        .send_message(TestMessage { value: 2 }.into(), None, &weak_ctx)
        .or(async {
            sleep(Duration::from_millis(20)).await;
            actor_ctx.graceful_shutdown();
            sleep(Duration::from_millis(500)).await;
            panic!("Timeout")
        })
        .await;

    // assert: a retryable error that carries the message
    match res {
        Err(e) => {
            assert!(
                matches!(
                    e.error,
                    MailboxSenderError::ActorStopped(
                        v_core::mailbox::ActorStoppedReasons::GracefulCancellationRequested
                    )
                ),
                "Expected `GracefulCancellationRequested`. Got: {:?}",
                e.error
            );
            assert_eq!(e.data.map(|ctx| ctx.message.value), Some(2));
        }
        Ok(()) => panic!("Expected the send to be rejected"),
    }

    // cleanup
    drop(tx);
    drop(rx);
    Ok(())
}
