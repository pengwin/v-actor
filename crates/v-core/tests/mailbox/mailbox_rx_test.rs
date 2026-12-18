use std::time::Duration;

use futures_lite::FutureExt;
use tokio::time::sleep;

use rstest::{fixture, rstest};

use test_log::test;

use v_core::actor::ActorParameters;
use v_core::context::ActorWithContext;
use v_core::mailbox::new_mailbox;

use v_core::runtime::Runtime;
use v_core::virtual_actor::VirtualActor;

use crate::actors::test_actor::TestActor;
use crate::actors::test_actor::TestMessage;
use crate::actors::test_actor::TestVirtualActor;

type TestEnvelope = <TestVirtualActor as VirtualActor>::Envelope;

#[fixture]
fn runtime() -> Runtime {
    Runtime::default()
}

#[rstest]
#[test(tokio::test)]
async fn test_should_drain_messages_mailbox_if_graceful_shutdown(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let actor_ctx = TestActor::new_ctx(&42, &ActorParameters::default(), &runtime_ref);
    let weak_ctx = actor_ctx.downgrade();

    let (tx, mut rx) = new_mailbox::<TestVirtualActor>(10);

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
            TestEnvelope::MessageTestMessage(msg, _) => {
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
    drop(actor_ctx);
    drop(runtime_ref);
    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn test_should_not_wait_for_messages_if_ctx_cancelled(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let actor_ctx = TestActor::new_ctx(&42, &ActorParameters::default(), &runtime_ref);
    let weak_ctx = actor_ctx.downgrade();

    let (tx, mut rx) = new_mailbox::<TestVirtualActor>(10);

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

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn test_should_not_take_waiting_messages_if_runtime_cancelled(
    runtime: Runtime,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let actor_ctx = TestActor::new_ctx(&42, &ActorParameters::default(), &runtime_ref);
    let weak_ctx = actor_ctx.downgrade();

    let (tx, mut rx) = new_mailbox::<TestVirtualActor>(10);
    tx.send_message(TestMessage { value: 1 }.into(), None, &weak_ctx)
        .await
        .map_err(|e| e.error)?;

    // act
    drop(runtime);
    let envelope = rx
        .recv(&actor_ctx)
        .or(async {
            sleep(Duration::from_millis(100)).await;
            panic!("Timeout")
        })
        .await;

    // assert
    assert!(envelope.is_none());

    Ok(())
}
