use std::sync::Arc;
use std::sync::atomic::AtomicU8;
use std::sync::atomic::Ordering;
use std::time::Duration;

use futures_lite::FutureExt;

use googletest::prelude::{assert_that, eq, le};
use test_log::test;

use v_async_runtime::AsyncRuntime;
use v_core::actor::Actor;
use v_core::actor::ActorParameters;
use v_core::executor::registry::ExecutorRegistry;
use v_core::executor::registry::ExecutorRegistryBuilder;
use v_core::executor::single_threaded::SingleThreadedExecutorParams;
use v_core::executor::{ExecutorName, name_literal};
use v_core::registry::VirtualActorRegistry;
use v_core::utils::TasksLocalSet;
use v_core::virtual_actor::ActorAddressError;
use v_core::virtual_actor::ActorAddressInnerError;
use v_core::virtual_actor::MessageSendError;
use v_core::virtual_actor::VirtualActorAddress;
use v_tokio_runtime::TokioRuntime;

use v_core::actor::ActorRunnerParameters;
use v_core::context::RuntimeContext;
use v_core::message::MessageProcessingError;

use v_core::registry::RegistryBuilder;

use crate::actors::test_actor::{
    CommunicateMessage, ExternalCounterMessage, IncrementMessage, PanicMessage, SignalMessage,
    StopMessage, TestMessage, WaitMessage,
};
use crate::actors::test_actor::{TestActor, TestActorFactory, TestVirtualActor};

#[test]
fn assert_actor_send_error_size() {
    // Check that the size of the ActorAddressError enum is 128 bytes
    assert_that!(std::mem::size_of::<ActorAddressError>(), le(128));
}

static EXECUTOR_NAME: ExecutorName = name_literal!("test_executor");

#[test(tokio::test)]
async fn should_return_name_of_local_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let params = SingleThreadedExecutorParams {
        name: EXECUTOR_NAME.clone(),
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register(params)
        .build();

    let params = ActorRunnerParameters::<TokioRuntime, TestActorFactory>::new(
        ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        TestActorFactory,
    );

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(EXECUTOR_NAME.clone(), params, None)
        .build();

    let ctx = RuntimeContext::new(tracing::info_span!("test"), &registry, &executor_registry);

    // act
    let addr = ctx.local_addr::<TestVirtualActor>(&42)?;
    addr.send_local(TestMessage { value: 5 }.into()).await?;

    // assert
    assert_eq!(
        addr.name(),
        Some(<TestActor as Actor<TokioRuntime>>::name())
    );

    // cleanup
    cleanup(&registry, &executor_registry, &ctx).await;
    drop(ctx);
    Ok(())
}

#[test(tokio::test)]
async fn should_send_message() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let params = SingleThreadedExecutorParams {
        name: EXECUTOR_NAME.clone(),
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register(params)
        .build();

    let params = ActorRunnerParameters::<TokioRuntime, TestActorFactory>::new(
        ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        TestActorFactory,
    );

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(EXECUTOR_NAME.clone(), params, None)
        .build();

    let ctx = RuntimeContext::new(tracing::info_span!("test"), &registry, &executor_registry);

    // act
    let addr = ctx.local_addr::<TestVirtualActor>(&42)?;

    let res = addr.send_local(TestMessage { value: 5 }.into()).await?;

    // assert
    assert_that!(
        addr.name().as_ref(),
        eq(Some(&<TestActor as Actor<TokioRuntime>>::name()))
    );
    assert_that!(res, eq(10));

    // cleanup
    cleanup(&registry, &executor_registry, &ctx).await;
    drop(ctx);
    Ok(())
}

#[test(tokio::test)]
async fn should_dispatch_message() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let params = SingleThreadedExecutorParams {
        name: EXECUTOR_NAME.clone(),
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register(params)
        .build();

    let params = ActorRunnerParameters::<TokioRuntime, TestActorFactory>::new(
        ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        TestActorFactory,
    );

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(EXECUTOR_NAME.clone(), params, None)
        .build();

    let ctx = RuntimeContext::new(tracing::info_span!("test"), &registry, &executor_registry);

    // act
    let addr = ctx.local_addr::<TestVirtualActor>(&42)?;

    addr.dispatch_local(IncrementMessage.into()).await?;
    addr.dispatch_local(IncrementMessage.into()).await?;
    let state = addr.send_local(IncrementMessage.into()).await?;

    // assert
    assert_eq!(state, 3);

    // cleanup
    cleanup(&registry, &executor_registry, &ctx).await;
    drop(ctx);
    Ok(())
}

#[test(tokio::test)]
async fn should_return_panic() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let params = SingleThreadedExecutorParams {
        name: EXECUTOR_NAME.clone(),
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register(params)
        .build();

    let params = ActorRunnerParameters::<TokioRuntime, TestActorFactory>::new(
        ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        TestActorFactory,
    );

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(EXECUTOR_NAME.clone(), params, None)
        .build();

    let ctx = RuntimeContext::new(tracing::info_span!("test"), &registry, &executor_registry);

    let addr = ctx.local_addr::<TestVirtualActor>(&42)?;
    // send message to activate actor
    let _ = addr.send_local(TestMessage { value: 5 }.into()).await?;

    // act
    let msg = "SomeText";
    let res = addr
        .send_local(
            PanicMessage {
                value: msg.to_string(),
            }
            .into(),
        )
        .await;

    // asserts
    match res {
        Err(ActorAddressError {
            actor: _,
            message: _,
            actor_id: _,
            error:
                ActorAddressInnerError::SendError(MessageSendError::MessageProcessingError(
                    MessageProcessingError::HandlerPanic(panic_msg),
                )),
        }) => {
            assert_eq!(panic_msg, format!("PanicMessage: {msg}"));
        }
        _ => panic!("Expected result {res:?}"),
    }

    // cleanup
    cleanup(&registry, &executor_registry, &ctx).await;
    drop(ctx);
    Ok(())
}

#[test(tokio::test)]
async fn should_restart_stopped_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let params = SingleThreadedExecutorParams {
        name: EXECUTOR_NAME.clone(),
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register(params)
        .build();

    let params = ActorRunnerParameters::<TokioRuntime, TestActorFactory>::new(
        ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        TestActorFactory,
    );

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(EXECUTOR_NAME.clone(), params, None)
        .build();

    let ctx = RuntimeContext::new(tracing::info_span!("test"), &registry, &executor_registry);

    let addr = ctx.local_addr::<TestVirtualActor>(&42)?;
    // send message to activate actor
    let _ = addr.send_local(TestMessage { value: 5 }.into()).await?;

    // send messages to increment the state
    addr.send_local(IncrementMessage.into()).await?;
    addr.send_local(IncrementMessage.into()).await?;
    let old_state = addr.send_local(IncrementMessage.into()).await?;
    assert_eq!(old_state, 3);

    // act
    // stop the actor to reset state
    addr.send_local(StopMessage.into()).await?;
    for _ in 0..10 {
        addr.send_local(IncrementMessage.into()).await?;
    }
    let res = addr.send_local(IncrementMessage.into()).await?;

    // asserts
    assert_eq!(res, 11);

    // cleanup
    cleanup(&registry, &executor_registry, &ctx).await;
    drop(ctx);
    Ok(())
}

#[test(tokio::test)]
async fn should_reactivate_removed_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let params = SingleThreadedExecutorParams {
        name: EXECUTOR_NAME.clone(),
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register(params)
        .build();

    let params = ActorRunnerParameters::<TokioRuntime, TestActorFactory>::new(
        ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        TestActorFactory,
    );

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(EXECUTOR_NAME.clone(), params, None)
        .build();

    let ctx = RuntimeContext::new(tracing::info_span!("test"), &registry, &executor_registry);

    let addr = ctx.local_addr::<TestVirtualActor>(&42)?;

    // send messages to increment the state
    addr.send_local(IncrementMessage.into()).await?;
    addr.send_local(IncrementMessage.into()).await?;
    let old_state = addr.send_local(IncrementMessage.into()).await?;
    assert_eq!(old_state, 3);

    // act
    // stop the actor to reset state
    addr.send_local(StopMessage.into()).await?;
    registry.remove_if_stopped::<TestVirtualActor>(&42)?;
    let res = addr.send_local(IncrementMessage.into()).await?;

    // asserts
    assert_eq!(res, 1);

    // cleanup
    cleanup(&registry, &executor_registry, &ctx).await;
    drop(ctx);
    Ok(())
}

#[test(tokio::test)]
async fn should_communicate_other_actors() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let params = SingleThreadedExecutorParams {
        name: EXECUTOR_NAME.clone(),
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register(params)
        .build();

    let params = ActorRunnerParameters::<TokioRuntime, TestActorFactory>::new(
        ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        TestActorFactory,
    );

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(EXECUTOR_NAME.clone(), params, None)
        .build();

    let ctx = RuntimeContext::new(tracing::info_span!("test"), &registry, &executor_registry);

    let addr = ctx.local_addr::<TestVirtualActor>(&42)?;
    let msg = CommunicateMessage { value: 5 };

    // act
    let res = addr.send_local(msg.into()).await??;

    // asserts
    assert_eq!(res, 15);

    // cleanup
    cleanup(&registry, &executor_registry, &ctx).await;
    drop(ctx);
    Ok(())
}

#[test(tokio::test)]
async fn should_process_dispatched_messages_after_graceful_shutdown()
-> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let params = SingleThreadedExecutorParams {
        name: EXECUTOR_NAME.clone(),
        stack_size: None,
        start_queue_limit: 10,
    };
    let executor_registry = ExecutorRegistryBuilder::<TokioRuntime>::default()
        .register(params)
        .build();

    let params = ActorRunnerParameters::<TokioRuntime, TestActorFactory>::new(
        ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        TestActorFactory,
    );

    let registry = RegistryBuilder::<TokioRuntime>::default()
        .register_with_parameters(EXECUTOR_NAME.clone(), params, None)
        .build();

    let ctx = RuntimeContext::new(tracing::info_span!("test"), &registry, &executor_registry);

    let addr = ctx.local_addr::<TestVirtualActor>(&42)?;

    let counter = Arc::new(AtomicU8::new(0));

    let wait_mgs = WaitMessage::new(Duration::from_millis(100));
    let signal_msg = SignalMessage::new(); // message should be executed at the end

    let wait_ct = signal_msg.notify.clone();
    let ct = wait_mgs.notify.clone();

    // act
    addr.dispatch_local(wait_mgs.into()).await?;
    addr.dispatch_local(StopMessage.into()).await?;
    addr.dispatch_local(
        ExternalCounterMessage {
            counter: counter.clone(),
        }
        .into(),
    )
    .await?;
    addr.dispatch_local(
        ExternalCounterMessage {
            counter: counter.clone(),
        }
        .into(),
    )
    .await?;
    addr.dispatch_local(
        ExternalCounterMessage {
            counter: counter.clone(),
        }
        .into(),
    )
    .await?;
    addr.dispatch_local(signal_msg.into()).await?;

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
    cleanup(&registry, &executor_registry, &ctx).await;
    drop(ctx);
    Ok(())
}

async fn cleanup<R: AsyncRuntime>(
    registry: &VirtualActorRegistry<R>,
    executors: &ExecutorRegistry<R>,
    ctx: &RuntimeContext<R>,
) {
    let timeout = Duration::from_secs(1);
    let mut waiters = TasksLocalSet::new(timeout);
    registry.graceful_shutdown(&mut waiters);
    let res = waiters.wait().await;
    assert!(
        res.timed_out == 0,
        "Timed out actors graceful shutdown {res:?}"
    );
    ctx.ct().cancel();

    let res = executors.wait_shutdown(timeout).await;
    assert!(res.timed_out == 0, "Timed out executors shutdown {res:?}");
}
