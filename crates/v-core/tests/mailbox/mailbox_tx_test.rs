use std::time::Duration;

use futures_lite::FutureExt;
use tokio::time::sleep;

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
async fn test_should_not_send_messages_if_actor_context_canceled()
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
    assert!(matches!(res, Err(MailboxSenderError::ActorStopped)));

    // cleanup
    drop(tx);
    drop(rx);

    Ok(())
}

#[tokio::test]
async fn test_should_not_send_messages_if_runtime_context_canceled()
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
    assert!(matches!(res, Err(MailboxSenderError::ActorStopped)));

    // cleanup
    drop(tx);
    drop(rx);

    Ok(())
}
