use std::time::Duration;

use futures_lite::FutureExt;
use tokio::time::sleep;

use test_log::test;

use v_core::actor::ActorParameters;
use v_core::context::ActorContext;
use v_core::executor::registry::ExecutorRegistryBuilder;
use v_core::mailbox::new_mailbox;
use v_tokio_runtime::TokioRuntime;

use v_core::context::RuntimeContext;

use crate::actors::test_actor::TestEnvelope;
use crate::actors::test_actor::TestMessage;
use crate::actors::test_actor::TestVirtualActor;
use v_core::registry::RegistryBuilder;

#[test(tokio::test)]
async fn test_should_drain_messages_mailbox_if_graceful_shutdown()
-> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let registry = RegistryBuilder::<TokioRuntime>::default().build();
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default().build();
    let runtime_ctx =
        RuntimeContext::new(tracing::info_span!("test"), &registry, &executor_registry);
    let ctx = runtime_ctx.new_ctx(&ActorParameters::default());

    let (tx, mut rx) = new_mailbox::<TokioRuntime, TestVirtualActor>(10);

    let actor_ctx = ActorContext::<TokioRuntime, TestVirtualActor>::new(&42, ctx, &tx);
    let weak_ctx = actor_ctx.downgrade();

    // act
    tx.send_message(TestMessage { value: 1 }.into(), None, &weak_ctx)
        .await
        .map_err(|e| e.error)?;
    tx.send_message(TestMessage { value: 2 }.into(), None, &weak_ctx)
        .await
        .map_err(|e| e.error)?;
    tx.send_message(TestMessage { value: 3 }.into(), None, &weak_ctx)
        .await
        .map_err(|e| e.error)?;

    actor_ctx.graceful_shutdown();

    let mut res_vec = Vec::new();

    while let Some(envelope) = rx
        .recv(&actor_ctx)
        .or(async {
            sleep(Duration::from_millis(100)).await;
            panic!("Timeout")
        })
        .await
    {
        match envelope {
            TestEnvelope::Test((msg, _)) => {
                res_vec.push(msg.message.value);
            }
            _ => {
                panic!("Unexpected message");
            }
        }
    }

    // assert
    assert_eq!(res_vec, vec![1, 2, 3]);

    // cleanup
    drop(tx);

    Ok(())
}

#[test(tokio::test)]
async fn test_should_not_wait_for_messages_if_ctx_cancelled()
-> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let registry = RegistryBuilder::<TokioRuntime>::default().build();
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default().build();
    let runtime_ctx =
        RuntimeContext::new(tracing::info_span!("test"), &registry, &executor_registry);
    let ctx = runtime_ctx.new_ctx(&ActorParameters::default());

    let (tx, mut rx) = new_mailbox::<TokioRuntime, TestVirtualActor>(10);
    let actor_ctx = ActorContext::<TokioRuntime, TestVirtualActor>::new(&42, ctx, &tx);
    let weak_ctx = actor_ctx.downgrade();

    // act
    tx.send_message(TestMessage { value: 1 }.into(), None, &weak_ctx)
        .await
        .map_err(|e| e.error)?;
    tx.send_message(TestMessage { value: 2 }.into(), None, &weak_ctx)
        .await
        .map_err(|e| e.error)?;
    tx.send_message(TestMessage { value: 3 }.into(), None, &weak_ctx)
        .await
        .map_err(|e| e.error)?;
    actor_ctx.stop();

    let envelope = rx
        .recv(&actor_ctx)
        .or(async {
            sleep(Duration::from_millis(100)).await;
            panic!("Timeout")
        })
        .await;

    // assert
    assert!(envelope.is_none());

    // cleanup
    drop(tx);

    Ok(())
}
