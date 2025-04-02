use std::time::Duration;

use v_core_runtime::{LocalSetExecutor, Runtime, ThreadExecutor};

use crate::{actor_runner::new_actor_spawner_bundle, utils::Promise, virtual_actor::ActorHandle};

use super::{
    Executor, ExecutorError, ExecutorHandler, ExecutorJoinHandle, types::SpawnerMailboxPromise,
};

/// A single-threaded executor for running virtual actors.
pub struct SingleThreadedExecutor<R: Runtime> {
    thread_executor: Option<R::ThreadExecutor>,
    start_queue_limit: usize,
}

impl<R: Runtime> SingleThreadedExecutor<R> {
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
            thread_executor: Some(R::new_thread_executor(name, stack_size)),
            start_queue_limit,
        }
    }
}

impl<R: Runtime> Executor<R> for SingleThreadedExecutor<R> {
    async fn start(
        &mut self,
    ) -> Result<(ExecutorHandler<R>, ExecutorJoinHandle<R>), ExecutorError> {
        let thread_executor = self
            .thread_executor
            .take()
            .ok_or(ExecutorError::AlreadyStarted("thread executor is empty"))?;

        // promise of promise, because we need to wait for thread to start and then actor task to start
        let (promise_resolver, promise) = Promise::<R, SpawnerMailboxPromise<R>>::new();

        let start_queue_limit = self.start_queue_limit;
        let join_handle = thread_executor
            .start(move || async move {
                let lt_executor = R::new_local_set_executor();
                // start local set executor on the executor's thread
                lt_executor
                    .run(async move |spawner| {
                        let mut spawner_bundle =
                            new_actor_spawner_bundle::<R>(&spawner, start_queue_limit);

                        // return mailbox callback to the caller
                        promise_resolver.resolve(spawner_bundle.mailbox_promise)?;

                        // start the [`ActorSpawner`] actor, this will block thread on the actor loop
                        spawner_bundle.runner.run().await?;

                        Result::<(), ExecutorError>::Ok(())
                    })
                    .await
            })
            .await?;

        let mut join_handle = ExecutorJoinHandle::new(join_handle);

        // Wait for the executor to finish for half a second to ensure that it's started without errors
        // and ready to receive messages.
        let wait_res = join_handle.wait(Duration::from_millis(500)).await;

        // wait for both executor thread and task to start
        let spawner_mailbox = promise.wait().await?.wait().await?;
        let spawner_handle = ActorHandle::without_task(spawner_mailbox);

        if let Some(Err(executor_error)) = wait_res {
            return Err(executor_error);
        }

        let handle = ExecutorHandler::new(spawner_handle);

        Ok((handle, join_handle))
    }
}

#[cfg(test)]
mod tests {

    use crate::executor::Executor;
    use crate::executor::single_threaded_executor::SingleThreadedExecutor;

    #[tokio::test]
    #[allow(clippy::expect_used)]
    async fn test_single_threaded_executor() {
        let mut executor =
            SingleThreadedExecutor::<v_tokio_runtime::TokioRuntime>::new("test_executor", None, 10);
        executor.start().await.expect("Failed to start executor");
    }
}
