use std::time::Duration;

use rstest::{fixture, rstest};
use test_log::test;

use v_core::context::RequestContext;
use v_core::executor::registry::{
    ExecutorRegistry, ExecutorRegistryBuilder, ExecutorsRegistryError,
};
use v_core::executor::single_threaded::{SingleThreadedExecutor, SingleThreadedExecutorParams};
use v_core::executor::{Executor, ExecutorName};
use v_core::runtime::Runtime;
use v_core::utils::TasksLocalSet;

#[fixture]
fn executor_name() -> ExecutorName {
    "test_executor".into()
}

#[fixture]
fn runtime() -> Runtime {
    Runtime::default()
}

#[fixture]
fn st_params(executor_name: ExecutorName) -> SingleThreadedExecutorParams {
    SingleThreadedExecutorParams {
        name: executor_name,
        ..Default::default()
    }
}

/// A registry with one single-threaded executor called `executor_name`.
#[fixture]
fn single_executor_registry(st_params: SingleThreadedExecutorParams) -> ExecutorRegistry {
    ExecutorRegistryBuilder::default()
        .register(st_params)
        .build()
}

#[fixture]
fn empty_registry() -> ExecutorRegistry {
    ExecutorRegistryBuilder::default().build()
}

#[fixture]
fn graceful_waiters() -> TasksLocalSet {
    TasksLocalSet::new(Duration::from_secs(1))
}

#[fixture]
fn executor(st_params: SingleThreadedExecutorParams) -> SingleThreadedExecutor {
    SingleThreadedExecutor::new(&st_params)
}

#[rstest]
#[test(tokio::test)]
async fn test_single_threaded_executor_drop_handle(
    runtime: Runtime,
    executor: SingleThreadedExecutor,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let (executor_handle, mut join_handle) = executor
        .start(&RequestContext::default(), &runtime_ref)
        .await?;

    assert!(!join_handle.is_finished());

    // act
    drop(executor_handle); // drop handle to stop thread

    // assert
    join_handle
        .join()
        .ok_or("Failed to join executor thread")??;

    assert!(join_handle.is_finished());

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn test_single_threaded_executor_cancel_token(
    runtime: Runtime,
    executor: SingleThreadedExecutor,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime_ref = runtime.weak();
    let (executor_handle, join_handle) = executor
        .start(&RequestContext::default(), &runtime_ref)
        .await?;

    assert!(!join_handle.is_finished());

    // act
    drop(runtime); // drop handle to cancel token

    // assert
    let is_finished = join_handle
        .wait_for_finish(Duration::from_micros(10), Duration::from_millis(100))
        .await;
    assert!(
        is_finished,
        "Executor did not finish after cancel token was cancelled"
    );

    drop(executor_handle);
    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn test_executor_registry_wait_shutdown_includes_single_executor(
    runtime: Runtime,
    #[from(executor_name)] name: ExecutorName,
    #[from(single_executor_registry)] registry: ExecutorRegistry,
    mut graceful_waiters: TasksLocalSet,
) -> Result<(), Box<dyn std::error::Error>> {
    let runtime_ref = runtime.weak();

    let _exec_ref = registry
        .get_executor(&name, &RequestContext::default(), &runtime_ref)
        .await?;

    registry.graceful_shutdown(&mut graceful_waiters);
    let graceful_res = graceful_waiters.wait().await;
    assert_eq!(graceful_res.total, 1);
    assert_eq!(graceful_res.timed_out, 0);

    let wait_res = registry.wait_shutdown(Duration::from_secs(1)).await;
    assert_eq!(wait_res.total, 1);
    assert_eq!(wait_res.finished, 1);
    assert_eq!(wait_res.timed_out, 0);

    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn test_executor_registry_unknown_executor_does_not_leak(
    runtime: Runtime,
    #[from(empty_registry)] registry: ExecutorRegistry,
) {
    let runtime_ref = runtime.weak();
    let missing: ExecutorName = "does_not_exist".into();

    let err = registry
        .get_executor(&missing, &RequestContext::default(), &runtime_ref)
        .await;
    assert!(matches!(
        err,
        Err(ExecutorsRegistryError::ExecutorNotFound { .. })
    ));

    let wait_res = registry.wait_shutdown(Duration::from_millis(50)).await;
    assert_eq!(wait_res.total, 0);
}

#[rstest]
#[test(tokio::test)]
async fn test_wait_for_finish_zero_poll_interval_does_not_panic(
    runtime: Runtime,
    executor: SingleThreadedExecutor,
) -> Result<(), Box<dyn std::error::Error>> {
    let runtime_ref = runtime.weak();
    let (executor_handle, join_handle) = executor
        .start(&RequestContext::default(), &runtime_ref)
        .await?;

    let finished = join_handle
        .wait_for_finish(Duration::ZERO, Duration::from_millis(10))
        .await;
    assert!(!finished);

    drop(executor_handle);
    drop(runtime);
    Ok(())
}
