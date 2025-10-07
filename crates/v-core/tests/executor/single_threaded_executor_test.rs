use std::time::Duration;

use rstest::{fixture, rstest};
use test_log::test;

use v_core::context::{Handle, RequestContext};
use v_core::executor::single_threaded::{SingleThreadedExecutor, SingleThreadedExecutorParams};
use v_core::executor::{Executor, ExecutorName};
use v_core::runtime::RuntimeHandle;

#[fixture]
fn executor_name() -> ExecutorName {
    "test_executor".into()
}

#[fixture]
fn runtime_handle() -> RuntimeHandle {
    RuntimeHandle::default()
}

#[fixture]
fn st_params(executor_name: ExecutorName) -> SingleThreadedExecutorParams {
    SingleThreadedExecutorParams {
        name: executor_name,
        ..Default::default()
    }
}

#[fixture]
fn executor(st_params: SingleThreadedExecutorParams) -> SingleThreadedExecutor {
    SingleThreadedExecutor::new(&st_params)
}

#[rstest]
#[test(tokio::test)]
async fn test_single_threaded_executor_drop_handle(
    runtime_handle: RuntimeHandle,
    executor: SingleThreadedExecutor,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let ctx = runtime_handle.create_context();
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
    drop(runtime_handle);
    Ok(())
}

#[rstest]
#[test(tokio::test)]
async fn test_single_threaded_executor_cancel_token(
    runtime_handle: RuntimeHandle,
    executor: SingleThreadedExecutor,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let ctx = runtime_handle.create_context();
    let (executor_handle, join_handle) = executor.start(&RequestContext::default(), &ctx).await?;

    assert!(!join_handle.is_finished());

    // act
    drop(runtime_handle); // drop handle to cancel token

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
