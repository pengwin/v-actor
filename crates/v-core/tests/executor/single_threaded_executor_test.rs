use std::time::Duration;

use v_core::context::RuntimeContext;
use v_core::executor::Executor;
use v_core::executor::SingleThreadedExecutor;

#[tokio::test]
async fn test_single_threaded_executor_drop_handle() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let ctx = RuntimeContext::default();
    let mut executor =
        SingleThreadedExecutor::<v_tokio_runtime::TokioRuntime>::new("test_executor", None, 10);
    let (executor_handle, mut join_handle) = executor.start(&ctx).await?;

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

#[tokio::test]
async fn test_single_threaded_executor_cancel_token() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let ctx = RuntimeContext::default();
    let mut executor =
        SingleThreadedExecutor::<v_tokio_runtime::TokioRuntime>::new("test_executor", None, 10);
    let (executor_handle, join_handle) = executor.start(&ctx).await?;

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
