use std::time::Duration;

use futures_lite::FutureExt;
use tokio::time::sleep;

use googletest::prelude::{assert_that, eq};

use v_core::actor::ActorParameters;
use v_core::executor::registry::ExecutorRegistryBuilder;
use v_core::mailbox::MailboxSenderError;
use v_core::mailbox::new_mailbox;
use v_tokio_runtime::TokioRuntime;

use v_core::context::RuntimeContext;

use v_core::registry::RegistryBuilder;

use crate::actors::test_actor::TestActor;
use crate::actors::test_actor::TestMessage;
use crate::actors::test_actor::TestVirtualActor;

#[tokio::test]
async fn should_not_send_messages_if_actor_context_canceled()
-> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let registry = RegistryBuilder::<TokioRuntime>::default().build();
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default().build();
    let runtime_ctx = RuntimeContext::new(&registry, &executor_registry);
    let ctx = runtime_ctx.new_actor_ctx::<TestActor>(&ActorParameters::default());
    let weak_ctx = ctx.downgrade();

    let (tx, rx) = new_mailbox::<TokioRuntime, TestVirtualActor>(10);

    // act
    ctx.stop();

    let res = tx
        .send(TestMessage { value: 1 }, None, &weak_ctx)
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

#[tokio::test]
async fn should_not_send_messages_if_runtime_context_canceled()
-> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let registry = RegistryBuilder::<TokioRuntime>::default().build();
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default().build();
    let runtime_ctx = RuntimeContext::new(&registry, &executor_registry);
    let ctx = runtime_ctx.new_actor_ctx::<TestActor>(&ActorParameters::default());
    let weak_ctx = ctx.downgrade();

    let (tx, rx) = new_mailbox::<TokioRuntime, TestVirtualActor>(10);

    // act
    runtime_ctx.ct().cancel();

    let res = tx
        .send(TestMessage { value: 1 }, None, &weak_ctx)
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

#[tokio::test]
async fn should_not_send_messages_if_actor_ctx_dropped() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let registry = RegistryBuilder::<TokioRuntime>::default().build();
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default().build();
    let runtime_ctx = RuntimeContext::new(&registry, &executor_registry);
    let ctx = runtime_ctx.new_actor_ctx::<TestActor>(&ActorParameters::default());
    let weak_ctx = ctx.downgrade();

    let (tx, rx) = new_mailbox::<TokioRuntime, TestVirtualActor>(10);

    // act
    drop(ctx);

    let res = tx
        .send(TestMessage { value: 1 }, None, &weak_ctx)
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
    drop(tx);
    drop(rx);

    Ok(())
}

#[tokio::test]
async fn should_not_send_messages_if_graceful_cancellation_requested()
-> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let registry = RegistryBuilder::<TokioRuntime>::default().build();
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default().build();
    let runtime_ctx = RuntimeContext::new(&registry, &executor_registry);
    let ctx = runtime_ctx.new_actor_ctx::<TestActor>(&ActorParameters::default());
    let weak_ctx = ctx.downgrade();

    let (tx, rx) = new_mailbox::<TokioRuntime, TestVirtualActor>(10);

    // act
    ctx.graceful_shutdown();

    let res = tx
        .send(TestMessage { value: 1 }, None, &weak_ctx)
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
    drop(tx);
    drop(rx);

    Ok(())
}
