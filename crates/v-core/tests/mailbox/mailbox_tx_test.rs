use std::sync::Arc;
use std::time::Duration;

use futures_lite::FutureExt;
use tokio::time::sleep;

use test_log::test;

use googletest::prelude::{assert_that, eq};

use v_core::actor::ActorParameters;
use v_core::context::ActorContext;
use v_core::executor::registry::ExecutorRegistryBuilder;
use v_core::mailbox::MailboxSenderError;
use v_core::mailbox::new_mailbox;

use v_core::context::RuntimeContext;

use v_core::registry::RegistryBuilder;

use crate::actors::test_actor::TestMessage;
use crate::actors::test_actor::TestVirtualActor;
use crate::test_handle::TestRuntimeHandle;

#[test(tokio::test)]
async fn should_not_send_messages_if_actor_context_canceled()
-> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let registry = RegistryBuilder::default().build();
    let executor_registry = ExecutorRegistryBuilder::default().build();
    let handle = Arc::new(TestRuntimeHandle::new(registry, executor_registry));
    let runtime_ctx = RuntimeContext::new(&handle);
    let ctx = runtime_ctx.new_ctx(&ActorParameters::default());

    let (tx, rx) = new_mailbox::<TestVirtualActor>(10);
    let actor_ctx = ActorContext::<TestVirtualActor>::new(&42, ctx, &tx);
    let weak_ctx = actor_ctx.downgrade();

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

#[test(tokio::test)]
async fn should_not_send_messages_if_runtime_context_canceled()
-> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let registry = RegistryBuilder::default().build();
    let executor_registry = ExecutorRegistryBuilder::default().build();
    let runtime_handle = Arc::new(TestRuntimeHandle::new(registry, executor_registry));
    let runtime_ctx = RuntimeContext::new(&runtime_handle);
    let ctx = runtime_ctx.new_ctx(&ActorParameters::default());

    let (tx, rx) = new_mailbox::<TestVirtualActor>(10);
    let actor_ctx = ActorContext::<TestVirtualActor>::new(&42, ctx, &tx);
    let weak_ctx = actor_ctx.downgrade();

    // act
    runtime_handle.cancel();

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

#[test(tokio::test)]
async fn should_not_send_messages_if_actor_ctx_dropped() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let registry = RegistryBuilder::default().build();
    let executor_registry = ExecutorRegistryBuilder::default().build();
    let handle = Arc::new(TestRuntimeHandle::new(registry, executor_registry));
    let runtime_ctx = RuntimeContext::new(&handle);
    let ctx = runtime_ctx.new_ctx(&ActorParameters::default());

    let (tx, rx) = new_mailbox::<TestVirtualActor>(10);
    let actor_ctx = ActorContext::<TestVirtualActor>::new(&42, ctx, &tx);
    let weak_ctx = actor_ctx.downgrade();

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
    drop(tx);
    drop(rx);

    Ok(())
}

#[test(tokio::test)]
async fn should_not_send_messages_if_graceful_cancellation_requested()
-> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let registry = RegistryBuilder::default().build();
    let executor_registry = ExecutorRegistryBuilder::default().build();
    let handle = Arc::new(TestRuntimeHandle::new(registry, executor_registry));
    let runtime_ctx = RuntimeContext::new(&handle);
    let ctx = runtime_ctx.new_ctx(&ActorParameters::default());

    let (tx, rx) = new_mailbox::<TestVirtualActor>(10);
    let actor_ctx = ActorContext::<TestVirtualActor>::new(&42, ctx, &tx);
    let weak_ctx = actor_ctx.downgrade();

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
    drop(tx);
    drop(rx);

    Ok(())
}
