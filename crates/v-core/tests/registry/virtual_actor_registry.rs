use std::sync::Arc;
use std::sync::atomic::AtomicU8;
use std::sync::atomic::Ordering;
use std::time::Duration;

use futures_lite::FutureExt;
use v_core::actor::Actor;
use v_core::actor::ActorParameters;
use v_core::executor::SingleThreadedExecutorParams;
use v_core::executor::registry::ExecutorRegistryBuilder;
use v_core::virtual_actor::ActorAddressError;
use v_core::virtual_actor::MessageSendError;
use v_core::virtual_actor::VirtualActorAddress;
use v_tokio_runtime::TokioRuntime;

use v_core::actor::ActorRunnerParameters;
use v_core::context::RuntimeContext;
use v_core::message::MessageProcessingError;

use v_core::registry::RegistryBuilder;

use crate::actors::default_actor::DefaultActor;
use crate::actors::default_actor::DefaultVirtualActor;
use crate::actors::test_actor::{
    CommunicateMessage, ExternalCounterMessage, IncrementMessage, PanicMessage, SignalMessage,
    StopMessage, TestMessage, WaitMessage,
};
use crate::actors::test_actor::{TestActor, TestActorFactory, TestVirtualActor};

#[tokio::test]
async fn test_registry_contains_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let executor_name = "test_executor";
    let params = ActorRunnerParameters::<TokioRuntime, TestActor> {
        parameters: ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        factory: TestActorFactory,
    };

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
    let params = SingleThreadedExecutorParams {
        name: executor_name,
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register_single_threaded(params)
        .build();

    let params = ActorRunnerParameters::<TokioRuntime, TestActor> {
        parameters: ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        factory: TestActorFactory,
    };

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(executor_name, params)
        .build();

    let ctx = RuntimeContext::new(&registry, &executor_registry);

    // act
    let addr = registry.addr::<TestVirtualActor>(42, &ctx, None)?;

    let res = addr.send(TestMessage { value: 5 }).await?;

    // assert
    assert_eq!(addr.name(), <TestActor as Actor<TokioRuntime>>::name());
    assert_eq!(res, 10);

    // cleanup
    drop(ctx);
    Ok(())
}

#[tokio::test]
async fn test_registry_addr_send_panic() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let executor_name = "test_executor";
    let params = SingleThreadedExecutorParams {
        name: executor_name,
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register_single_threaded(params)
        .build();

    let params = ActorRunnerParameters::<TokioRuntime, TestActor> {
        parameters: ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        factory: TestActorFactory,
    };

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(executor_name, params)
        .build();

    let ctx = RuntimeContext::new(&registry, &executor_registry);

    let addr = registry.addr::<TestVirtualActor>(42, &ctx, None)?;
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
    let params = SingleThreadedExecutorParams {
        name: executor_name,
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register_single_threaded(params)
        .build();

    let params = ActorRunnerParameters::<TokioRuntime, TestActor> {
        parameters: ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        factory: TestActorFactory,
    };

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(executor_name, params)
        .build();

    let ctx = RuntimeContext::new(&registry, &executor_registry);

    let addr = registry.addr::<TestVirtualActor>(42, &ctx, None)?;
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
    let params = SingleThreadedExecutorParams {
        name: executor_name,
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register_single_threaded(params)
        .build();

    let params = ActorRunnerParameters::<TokioRuntime, TestActor> {
        parameters: ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        factory: TestActorFactory,
    };

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(executor_name, params)
        .build();

    let ctx = RuntimeContext::new(&registry, &executor_registry);

    let addr = registry.addr::<TestVirtualActor>(42, &ctx, None)?;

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
    let params = SingleThreadedExecutorParams {
        name: executor_name,
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register_single_threaded(params)
        .build();

    let params = ActorRunnerParameters::<TokioRuntime, TestActor> {
        parameters: ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        factory: TestActorFactory,
    };

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(executor_name, params)
        .build();

    let ctx = RuntimeContext::new(&registry, &executor_registry);

    let addr = registry.addr::<TestVirtualActor>(42, &ctx, None)?;
    let msg = CommunicateMessage { value: 5 };

    // act
    let res = addr.send(msg).await??;

    // asserts
    assert_eq!(res, 15);

    // cleanup
    drop(ctx);
    Ok(())
}

#[tokio::test]
async fn test_registry_addr_should_process_dispatched_messages_after_graceful_shutdown()
-> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let executor_name = "test_executor";
    let params = SingleThreadedExecutorParams {
        name: executor_name,
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register_single_threaded(params)
        .build();

    let params = ActorRunnerParameters::<TokioRuntime, TestActor> {
        parameters: ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        factory: TestActorFactory,
    };

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(executor_name, params)
        .build();

    let ctx = RuntimeContext::new(&registry, &executor_registry);

    let addr = registry.addr::<TestVirtualActor>(42, &ctx, None)?;

    let counter = Arc::new(AtomicU8::new(0));

    let wait_mgs = WaitMessage::new(Duration::from_millis(100));
    let signal_msg = SignalMessage::new(); // message should be executed at the end

    let wait_ct = signal_msg.notify.clone();
    let ct = wait_mgs.notify.clone();

    // act
    addr.dispatch_local(wait_mgs).await?;
    addr.dispatch(StopMessage).await?;
    addr.dispatch_local(ExternalCounterMessage {
        counter: counter.clone(),
    })
    .await?;
    addr.dispatch_local(ExternalCounterMessage {
        counter: counter.clone(),
    })
    .await?;
    addr.dispatch_local(ExternalCounterMessage {
        counter: counter.clone(),
    })
    .await?;
    addr.dispatch_local(signal_msg).await?;

    ct.notify_one();

    // asserts
    let timeout_fut = async {
        let duration = Duration::from_millis(200);
        tokio::time::sleep(duration).await;
        panic!("Timeout after {duration:?}");
    };
    wait_ct.notified().or(timeout_fut).await;
    let val = counter.load(Ordering::Relaxed);
    assert_eq!(val, 3);

    // cleanup
    drop(ctx);
    Ok(())
}

#[tokio::test]
async fn test_registry_default_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let executor_name = "test_executor";
    let params = SingleThreadedExecutorParams {
        name: executor_name,
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register_single_threaded(params)
        .build();

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register::<DefaultActor>(executor_name)
        .build();

    let ctx = RuntimeContext::new(&registry, &executor_registry);

    // act
    let addr = registry.addr::<DefaultVirtualActor>((), &ctx, None)?;
    let res = addr.send(()).await;

    // assert
    assert!(res.is_ok());

    // cleanup
    drop(ctx);
    Ok(())
}
