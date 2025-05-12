use std::time::Duration;

use test_log::test;

use googletest::prelude::{assert_that, container_eq};

use v_async_runtime::AsyncRuntime;
use v_core::actor::{ActorParameters, ActorRunnerParameters};
use v_core::context::{RequestContext, RuntimeContext};
use v_core::executor::registry::{ExecutorRegistry, ExecutorRegistryBuilder};
use v_core::executor::round_robbin::{RoundRobbinExecutor, RoundRobbinExecutorParams};
use v_core::executor::single_threaded::SingleThreadedExecutorParams;
use v_core::executor::{Executor, ExecutorName, name_literal};
use v_core::registry::{RegistryBuilder, VirtualActorRegistry};
use v_core::utils::TasksLocalSet;
use v_tokio_runtime::TokioRuntime;

use crate::actors::test_actor::{GetThreadNameMessage, TestActorFactory, TestVirtualActor};

static EXECUTOR_NAME: ExecutorName = name_literal!("test_executor");

#[test(tokio::test)]
async fn should_spawn_actor_on_different_threads() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let params = RoundRobbinExecutorParams {
        name: EXECUTOR_NAME.clone(),
        count: 4,
        params: SingleThreadedExecutorParams {
            name: EXECUTOR_NAME.clone(),
            stack_size: None,
            start_queue_limit: 10,
        },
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
    let mut thread_names = Vec::new();
    for i in 0..10 {
        let addr = ctx.local_addr::<TestVirtualActor>(&i)?;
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
    cleanup(&registry, &executor_registry, &ctx).await;
    drop(ctx);
    Ok(())
}

#[test(tokio::test)]
async fn test_round_robbin_executor_drop_handle() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let actor_registry = RegistryBuilder::<v_tokio_runtime::TokioRuntime>::default().build();
    let executor_registry = ExecutorRegistryBuilder::default().build();
    let ctx = RuntimeContext::new(
        tracing::info_span!("test"),
        &actor_registry,
        &executor_registry,
    );
    let params = RoundRobbinExecutorParams {
        name: EXECUTOR_NAME.clone(),
        count: 2,
        params: SingleThreadedExecutorParams::default(),
    };
    let executor = RoundRobbinExecutor::<v_tokio_runtime::TokioRuntime>::new(&params);
    let (executor_handle, mut join_handle) = executor
        .start(&RequestContext::<_>::default(), &ctx)
        .await?;

    assert!(!join_handle.is_finished());

    // act
    drop(executor_handle); // drop handle to stop thread

    // assert
    join_handle
        .join()
        .ok_or("Failed to join executor thread")??;

    assert!(join_handle.is_finished());
    drop(ctx); // prevent ctx from dropping before
    Ok(())
}

#[test(tokio::test)]
async fn test_robbin_executor_executor_cancel_token() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let actor_registry = RegistryBuilder::<v_tokio_runtime::TokioRuntime>::default().build();
    let executor_registry = ExecutorRegistryBuilder::default().build();
    let ctx = RuntimeContext::new(
        tracing::info_span!("test"),
        &actor_registry,
        &executor_registry,
    );
    let params = RoundRobbinExecutorParams {
        name: EXECUTOR_NAME.clone(),
        count: 2,
        params: SingleThreadedExecutorParams::default(),
    };
    let executor = RoundRobbinExecutor::<v_tokio_runtime::TokioRuntime>::new(&params);
    let (executor_handle, join_handle) = executor
        .start(&RequestContext::<_>::default(), &ctx)
        .await?;

    assert!(!join_handle.is_finished());

    // act
    ctx.ct().cancel();

    // assert
    let is_finished = join_handle
        .wait_for_finish(Duration::from_micros(10), Duration::from_millis(100))
        .await;
    assert!(
        is_finished,
        "Executor did not finish after cancel token was cancelled"
    );

    drop(executor_handle);
    drop(ctx); // prevent ctx from dropping before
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
