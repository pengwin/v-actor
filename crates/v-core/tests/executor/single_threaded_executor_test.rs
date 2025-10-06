use std::sync::Arc;
use std::time::Duration;

use test_log::test;

use v_core::context::{RequestContext, RuntimeContext};
use v_core::executor::registry::ExecutorRegistryBuilder;
use v_core::executor::single_threaded::{SingleThreadedExecutor, SingleThreadedExecutorParams};
use v_core::executor::{Executor, ExecutorName, name_literal};
use v_core::registry::RegistryBuilder;
use crate::test_handle::TestRuntimeHandle;

static EXECUTOR_NAME: ExecutorName = name_literal!("test_executor");

#[test(tokio::test)]
async fn test_single_threaded_executor_drop_handle() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let actor_registry = RegistryBuilder::default().build();
    let executor_registry = ExecutorRegistryBuilder::default().build();
    let runtime_handle = Arc::new(TestRuntimeHandle::new(actor_registry, executor_registry));
    let ctx = RuntimeContext::new(&runtime_handle);
    let params = SingleThreadedExecutorParams {
        name: EXECUTOR_NAME.clone(),
        ..Default::default()
    };
    let executor = SingleThreadedExecutor::new(&params);
    let (executor_handle, mut join_handle) =
        executor.start(&RequestContext::default(), &ctx).await?;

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
async fn test_single_threaded_executor_cancel_token() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let actor_registry = RegistryBuilder::default().build();
    let executor_registry = ExecutorRegistryBuilder::default().build();
    let runtime_handle = Arc::new(TestRuntimeHandle::new(actor_registry, executor_registry));
    let ctx = RuntimeContext::new(&runtime_handle);
    let params = SingleThreadedExecutorParams {
        name: EXECUTOR_NAME.clone(),
        ..Default::default()
    };
    let executor = SingleThreadedExecutor::new(&params);
    let (executor_handle, join_handle) = executor.start(&RequestContext::default(), &ctx).await?;

    assert!(!join_handle.is_finished());

    // act
    runtime_handle.cancel();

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
