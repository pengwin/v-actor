use std::time::Duration;

use futures_lite::FutureExt;
use v_async_runtime::{AsyncRuntime, LocalSetExecutor, ThreadExecutor};

use crate::{
    actor_runner::new_actor_spawner_bundle,
    context::{ActorContext, RuntimeContext},
    utils::Promise,
    virtual_actor::ActorHandle,
};

use super::{
    Executor, ExecutorError, ExecutorHandle, ExecutorJoinHandle, types::SpawnerMailboxPromise,
};

/// A single-threaded executor for running virtual actors.
pub struct SingleThreadedExecutor<R: AsyncRuntime> {
    executor_name: String,
    thread_executor: Option<R::ThreadExecutor>,
    start_queue_limit: usize,
}

impl<R: AsyncRuntime> SingleThreadedExecutor<R> {
    /// Creates a new single-threaded executor.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the executor's thread
    /// * `stack_size` - The stack size of the executor's thread
    /// * `start_queue_limit` - The limit of the actors to start in the queue
    #[must_use]
    pub fn new(name: &str, stack_size: Option<usize>, start_queue_limit: usize) -> Self {
        Self {
            executor_name: name.to_string(),
            thread_executor: Some(R::new_thread_executor(name, stack_size)),
            start_queue_limit,
        }
    }
}

impl<R: AsyncRuntime> Executor<R> for SingleThreadedExecutor<R> {
    async fn start(
        &mut self,
        ctx: &RuntimeContext<R>,
    ) -> Result<(ExecutorHandle<R>, ExecutorJoinHandle<R>), ExecutorError> {
        let thread_executor = self
            .thread_executor
            .take()
            .ok_or(ExecutorError::AlreadyStarted("thread executor is empty"))?;

        // promise of promise, because we need to wait for thread to start and then actor task to start
        let (promise_resolver, promise) = Promise::<R, SpawnerMailboxPromise<R>>::new();

        let executor_name = self.executor_name.clone();

        let poll_interval = Duration::from_millis(5);
        let mut timeout = ctx.config().task_start_timeout;
        if timeout < poll_interval {
            timeout = poll_interval;
        }

        let ctx = ctx.clone();

        let start_queue_limit = self.start_queue_limit;
        let join_handle = thread_executor
            .start(move || async move {
                let lt_executor = R::new_local_set_executor();
                // start local set executor on the executor's thread
                lt_executor
                    .run(async move |spawner| {
                        let mut spawner_bundle = new_actor_spawner_bundle::<R>(
                            &executor_name,
                            &spawner,
                            start_queue_limit,
                        );

                        let spawner_context = ActorContext::new(&ctx);

                        // return mailbox callback to the caller
                        promise_resolver.resolve(spawner_bundle.mailbox_promise)?;

                        // start the [`ActorSpawner`] actor, this will block thread on the actor loop
                        spawner_bundle.runner.run(spawner_context).await?;

                        Result::<(), ExecutorError>::Ok(())
                    })
                    .await
            })
            .await?;

        let mut join_handle = ExecutorJoinHandle::new(join_handle);

        let mailbox_promise = async {
            // wait for both executor thread and task to start
            let spawner_mailbox = promise.wait().await?.wait().await?;

            Ok(Some(spawner_mailbox))
        };

        let wait_thread = async {
            // Wait for the executor to finish to ensure that it's started without errors
            // and ready to receive messages.
            let is_finished = join_handle.wait_for_finish(poll_interval, timeout).await;
            if !is_finished {
                return Ok(None);
            }

            let wait_res = join_handle.wait(timeout).await;
            if let Some(wait_result) = wait_res {
                wait_result?;
                return Err(ExecutorError::ExecutorThreadFinishedWithoutErrors);
            }

            Ok(None)
        };

        let spawner_mailbox = mailbox_promise
            .or(wait_thread)
            .await?
            .ok_or(ExecutorError::ActorMailboxWaitTimeout)?;

        let spawner_handle = ActorHandle::without_task(spawner_mailbox);
        let handle = ExecutorHandle::new(spawner_handle);

        Ok((handle, join_handle))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use crate::executor::Executor;
    use crate::executor::single_threaded_executor::SingleThreadedExecutor;

    #[tokio::test]
    #[allow(clippy::expect_used)]
    async fn test_single_threaded_executor_drop_handle() {
        // arrange
        let ctx = crate::context::RuntimeContext::default();
        let mut executor =
            SingleThreadedExecutor::<v_tokio_runtime::TokioRuntime>::new("test_executor", None, 10);
        let (executor_handle, mut join_handle) = executor
            .start(&ctx)
            .await
            .expect("Failed to start executor");

        assert!(!join_handle.is_finished());

        // act
        drop(executor_handle); // drop handle to stop thread

        // assert
        join_handle
            .join()
            .expect("Failed to join executor")
            .expect("Executor finished with error");

        assert!(join_handle.is_finished());
        drop(ctx); // prevent ctx from dropping before
    }

    #[tokio::test]
    #[allow(clippy::expect_used)]
    async fn test_single_threaded_executor_cancel_token() {
        // arrange
        let ctx = crate::context::RuntimeContext::default();
        let mut executor =
            SingleThreadedExecutor::<v_tokio_runtime::TokioRuntime>::new("test_executor", None, 10);
        let (executor_handle, join_handle) = executor
            .start(&ctx)
            .await
            .expect("Failed to start executor");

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
    }
}
