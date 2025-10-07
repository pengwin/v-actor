use std::time::Duration;

use rstest::{fixture, rstest};
use test_log::test;

use googletest::prelude::{assert_that, container_eq};

use v_core::actor::{ActorParameters, ActorRunnerParameters};
use v_core::context::{Handle, RequestContext};
use v_core::executor::registry::ExecutorRegistry;
use v_core::executor::registry::ExecutorRegistryBuilder;
use v_core::executor::round_robbin::{RoundRobbinExecutor, RoundRobbinExecutorParams};
use v_core::executor::single_threaded::SingleThreadedExecutorParams;
use v_core::executor::{Executor, ExecutorName};
use v_core::registry::RegistryBuilder;
use v_core::registry::VirtualActorRegistry;
use v_core::runtime::RuntimeConfig;
use v_core::runtime::RuntimeHandle;

use crate::actors::test_actor::{GetThreadNameMessage, TestActorFactory, TestVirtualActor};

#[fixture]
fn executor_name() -> ExecutorName {
    "test_executor".into()
}

#[fixture]
fn st_params(executor_name: ExecutorName) -> SingleThreadedExecutorParams {
    SingleThreadedExecutorParams {
        name: executor_name,
        stack_size: None,
        start_queue_limit: 10,
    }
}

#[fixture]
fn round_robbin_params(
    executor_name: ExecutorName,
    st_params: SingleThreadedExecutorParams,
) -> RoundRobbinExecutorParams {
    RoundRobbinExecutorParams {
        name: executor_name,
        count: 4,
        params: st_params,
    }
}

#[fixture]
fn executor_registry(
    executor_name: ExecutorName,
    st_params: SingleThreadedExecutorParams,
) -> ExecutorRegistry {
    let params = RoundRobbinExecutorParams {
        name: executor_name,
        count: 4,
        params: st_params,
    };
    ExecutorRegistryBuilder::default().register(params).build()
}

#[fixture]
fn actor_registry(executor_name: ExecutorName) -> VirtualActorRegistry {
    let params = ActorRunnerParameters::<TestActorFactory>::new(
        ActorParameters {
            mailbox_size: 10,
            idle_timeout: None,
            ..Default::default()
        },
        TestActorFactory,
    );
    RegistryBuilder::default()
        .register_with_parameters(executor_name, params, None)
        .build()
}

#[fixture]
fn runtime_handle(
    executor_registry: ExecutorRegistry,
    actor_registry: VirtualActorRegistry,
) -> RuntimeHandle {
    RuntimeHandle::new(
        tracing::Span::none(),
        RuntimeConfig::default(),
        actor_registry,
        executor_registry,
    )
}

#[rstest]
#[test(tokio::test)]
async fn should_spawn_actor_on_different_threads(
    runtime_handle: RuntimeHandle,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ctx = runtime_handle.create_context();

    // act
    let mut thread_names = Vec::new();
    for i in 0..10 {
        let addr = runtime_ctx.local_addr::<TestVirtualActor>(&i)?;
        let thread_name = addr.send_local(GetThreadNameMessage.into()).await?;
        thread_names.push(thread_name);
    }

    // assert
    let expected_thread_names = vec![
        "test_executor",
        "test_executor-1",
        "test_executor-2",
        "test_executor-3",
        "test_executor",
        "test_executor-1",
        "test_executor-2",
        "test_executor-3",
        "test_executor",
        "test_executor-1",
    ];
    assert_that!(&thread_names, container_eq(expected_thread_names));

    // cleanup
    drop(runtime_ctx);
    drop(runtime_handle);
    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn test_round_robbin_executor_drop_handle(
    round_robbin_params: RoundRobbinExecutorParams,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_handle = RuntimeHandle::default();
    let runtime_ctx = runtime_handle.create_context();
    let executor = RoundRobbinExecutor::new(&round_robbin_params);
    let (executor_handle, mut join_handle) = executor
        .start(&RequestContext::default(), &runtime_ctx)
        .await?;

    assert!(!join_handle.is_finished());

    // act
    drop(executor_handle); // drop handle to stop thread

    // assert
    join_handle
        .join()
        .ok_or("Failed to join executor thread")??;

    assert!(join_handle.is_finished());

    // cleanup
    drop(runtime_ctx);
    drop(runtime_handle);
    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn test_robbin_executor_executor_cancel_token(
    round_robbin_params: RoundRobbinExecutorParams,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let actor_registry = RegistryBuilder::default().build();
    let executor_registry = ExecutorRegistryBuilder::default().build();
    let runtime_handle = RuntimeHandle::new(
        tracing::Span::none(),
        RuntimeConfig::default(),
        actor_registry,
        executor_registry,
    );
    let runtime_ctx = runtime_handle.create_context();
    let executor = RoundRobbinExecutor::new(&round_robbin_params);
    let (executor_handle, join_handle) = executor
        .start(&RequestContext::default(), &runtime_ctx)
        .await?;

    assert!(!join_handle.is_finished());

    // act
    runtime_handle.shutdown(Duration::from_millis(100)).await;

    // assert
    let is_finished = join_handle
        .wait_for_finish(Duration::from_micros(10), Duration::from_millis(100))
        .await;
    assert!(
        is_finished,
        "Executor did not finish after cancel token was cancelled"
    );

    // cleanup
    drop(executor_handle);
    drop(runtime_ctx);
    drop(runtime_handle);
    Ok(())
}
