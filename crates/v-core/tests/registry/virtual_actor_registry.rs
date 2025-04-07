use v_core::actor::ActorAddressError;
use v_core::executor::registry::ExecutorRegistryBuilder;
use v_core::virtual_actor::MessageSendError;
use v_tokio_runtime::TokioRuntime;

use v_core::actor::ActorParameters;
use v_core::context::RuntimeContext;
use v_core::message::MessageProcessingError;

use v_core::registry::RegistryBuilder;

use crate::actors::test_actor::CommunicateMessage;
use crate::actors::test_actor::IncrementMessage;
use crate::actors::test_actor::PanicMessage;
use crate::actors::test_actor::StopMessage;
use crate::actors::test_actor::{TestActor, TestActorFactory, TestMessage, TestVirtualActor};

#[tokio::test]
#[allow(clippy::expect_used)]
async fn test_registry_contains_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let executor_name = "test_executor";
    let params = ActorParameters::<TokioRuntime, TestActor>::new(10, TestActorFactory);

    // act
    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(executor_name, params)
        .build();

    // assert
    assert!(registry.contains::<TestVirtualActor>());

    Ok(())
}

#[tokio::test]
async fn test_registry_addr_send_message() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let executor_name = "test_executor";
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register_single_threaded(executor_name, None, 10)
        .build();

    let params = ActorParameters::<TokioRuntime, TestActor>::new(10, TestActorFactory);

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(executor_name, params)
        .build();

    let ctx = RuntimeContext::new(&registry, &executor_registry);

    // act
    let addr = registry.addr::<TestVirtualActor>(42, &ctx)?;

    let res = addr.send(TestMessage { value: 5 }).await?;

    // assert
    assert_eq!(res, 10);

    // cleanup
    drop(ctx);
    Ok(())
}

#[tokio::test]
async fn test_registry_addr_send_panic() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let executor_name = "test_executor";
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register_single_threaded(executor_name, None, 10)
        .build();

    let params = ActorParameters::<TokioRuntime, TestActor>::new(10, TestActorFactory);

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(executor_name, params)
        .build();

    let ctx = RuntimeContext::new(&registry, &executor_registry);

    let addr = registry.addr::<TestVirtualActor>(42, &ctx)?;
    // send message to activate actor
    let _ = addr.send(TestMessage { value: 5 }).await?;

    // act
    let msg = "SomeText";
    let res = addr
        .send(PanicMessage {
            value: msg.to_string(),
        })
        .await;

    // asserts
    match res {
        Err(ActorAddressError::SendError {
            actor: _,
            message: _,
            actor_id: _,
            error:
                MessageSendError::MessageProcessingError(MessageProcessingError::HandlerPanic(
                    panic_msg,
                )),
        }) => {
            assert_eq!(panic_msg, format!("PanicMessage: {msg}"));
        }
        _ => panic!("Expected result {res:?}"),
    }

    // cleanup
    drop(ctx);
    Ok(())
}

#[tokio::test]
async fn test_registry_addr_should_restart_stopped_actor() -> Result<(), Box<dyn std::error::Error>>
{
    // arrange
    let executor_name = "test_executor";
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register_single_threaded(executor_name, None, 10)
        .build();

    let params = ActorParameters::<TokioRuntime, TestActor>::new(10, TestActorFactory);

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(executor_name, params)
        .build();

    let ctx = RuntimeContext::new(&registry, &executor_registry);

    let addr = registry.addr::<TestVirtualActor>(42, &ctx)?;
    // send message to activate actor
    let _ = addr.send(TestMessage { value: 5 }).await?;

    // send messages to increment the state
    addr.send(IncrementMessage).await?;
    addr.send(IncrementMessage).await?;
    let old_state = addr.send(IncrementMessage).await?;
    assert_eq!(old_state, 3);

    // act
    // stop the actor to reset state
    addr.send(StopMessage).await?;
    let res = addr.send(IncrementMessage).await?;

    // asserts
    assert_eq!(res, 1);

    // cleanup
    drop(ctx);
    Ok(())
}

#[tokio::test]
async fn test_registry_addr_should_reactivate_removed_actor()
-> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let executor_name = "test_executor";
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register_single_threaded(executor_name, None, 10)
        .build();

    let params = ActorParameters::<TokioRuntime, TestActor>::new(10, TestActorFactory);

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(executor_name, params)
        .build();

    let ctx = RuntimeContext::new(&registry, &executor_registry);

    let addr = registry.addr::<TestVirtualActor>(42, &ctx)?;

    // send messages to increment the state
    addr.send(IncrementMessage).await?;
    addr.send(IncrementMessage).await?;
    let old_state = addr.send(IncrementMessage).await?;
    assert_eq!(old_state, 3);

    // act
    // stop the actor to reset state
    addr.send(StopMessage).await?;
    registry.remove::<TestVirtualActor>(&42)?;
    let res = addr.send(IncrementMessage).await?;

    // asserts
    assert_eq!(res, 1);

    // cleanup
    drop(ctx);
    Ok(())
}

#[tokio::test]
async fn test_registry_addr_should_communicate_other_actors()
-> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let executor_name = "test_executor";
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register_single_threaded(executor_name, None, 10)
        .build();

    let params = ActorParameters::<TokioRuntime, TestActor>::new(10, TestActorFactory);

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(executor_name, params)
        .build();

    let ctx = RuntimeContext::new(&registry, &executor_registry);

    let addr = registry.addr::<TestVirtualActor>(42, &ctx)?;
    let msg = CommunicateMessage { value: 5 };

    // act
    let res = addr.send(msg).await??;

    // asserts
    assert_eq!(res, 15);

    // cleanup
    drop(ctx);
    Ok(())
}
