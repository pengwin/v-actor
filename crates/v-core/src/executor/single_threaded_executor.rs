use std::{marker::PhantomData, time::Duration};

use futures_lite::FutureExt;
use v_async_runtime::{AsyncRuntime, LocalSetExecutor, ThreadExecutor};

use crate::{
    actor::{Actor, ActorParameters},
    actor_handle::ActorHandle,
    actor_runner::{ActorSpawner, new_actor_spawner_bundle},
    context::{Context, RuntimeContext},
    utils::{Promise, PromiseResolver},
};

use super::{
    Executor, ExecutorError, ExecutorHandle, ExecutorJoinHandle, ExecutorName, ResultFuture,
    types::SpawnerMailboxPromise,
};

/// Parameters for the [`SingleThreadedExecutor`].
#[derive(Clone)]
pub struct SingleThreadedExecutorParams {
    /// The name of the executor's thread.
    pub name: ExecutorName,
    /// The stack size of the executor's thread.
    pub stack_size: Option<usize>,
    /// The limit of the actors to start in the queue.
    pub start_queue_limit: usize,
}

impl Default for SingleThreadedExecutorParams {
    fn default() -> Self {
        Self {
            name: "default",
            stack_size: None,
            start_queue_limit: 65535,
        }
    }
}

/// A single-threaded executor for running virtual actors.
pub struct SingleThreadedExecutor<R: AsyncRuntime> {
    _r: PhantomData<fn(R) -> R>,
    params: SingleThreadedExecutorParams,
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
    pub fn new(params: &SingleThreadedExecutorParams) -> Self {
        Self {
            _r: PhantomData,
            params: params.clone(),
        }
    }

    const fn create_spawner_params(&self) -> ActorParameters {
        let mailbox_size = self.params.start_queue_limit;
        ActorParameters {
            mailbox_size,
            idle_timeout: None,
            gc_period: None,
            graceful_shutdown_timeout: Duration::from_secs(20),
            shutdown_timeout: Duration::from_secs(50),
        }
    }

    async fn start_inner(
        &self,
        runtime_context: &RuntimeContext<R>,
    ) -> Result<(ExecutorHandle<R>, ExecutorJoinHandle<R>), ExecutorError> {
        // promise of promise, because we need to wait for thread to start and then actor task to start
        let (promise_resolver, promise) = Promise::<R, SpawnerMailboxPromise<R>>::new();

        let spawner_parameters = self.create_spawner_params();
        let spawner_context = runtime_context.new_ctx(&spawner_parameters);
        let weak_ctx = spawner_context.downgrade();

        let thread_executor = R::new_thread_executor(self.params.name, self.params.stack_size);

        let spawner_loop = SpawnerLoop::<R> {
            executor_name: self.params.name,
            spawner_context,
            spawner_parameters,
            promise_resolver,
        };
        let join_handle = thread_executor.start(move || spawner_loop.run())?;

        let mut join_handle = ExecutorJoinHandle::new(join_handle);

        let mailbox_promise = async {
            // wait for both executor thread and task to start
            let spawner_mailbox = promise.wait().await?.wait().await?;

            Result::<_, ExecutorError>::Ok(Some(spawner_mailbox))
        };

        let poll_interval = Duration::from_millis(5);
        let timeout = runtime_context.config().task_start_timeout;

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

        let spawner_handle =
            ActorHandle::without_task(ActorSpawner::<R>::name(), spawner_mailbox, weak_ctx);
        let handle = ExecutorHandle::new(spawner_handle);

        Ok((handle, join_handle))
    }
}

impl<R: AsyncRuntime> Executor<R> for SingleThreadedExecutor<R> {
    fn start<'async_trait>(
        &'async_trait self,
        context: &'async_trait RuntimeContext<R>,
    ) -> ResultFuture<'async_trait, R>
    where
        Self: 'async_trait,
    {
        Box::pin(self.start_inner(context))
    }
}

struct SpawnerLoop<R: AsyncRuntime> {
    executor_name: ExecutorName,
    spawner_context: Context<R>,
    spawner_parameters: ActorParameters,
    promise_resolver: PromiseResolver<R, SpawnerMailboxPromise<R>>,
}

impl<R: AsyncRuntime> SpawnerLoop<R> {
    async fn run(self) -> Result<(), ExecutorError> {
        let lt_executor = R::LocalSetExecutor::default();
        // start local set executor on the executor's thread
        lt_executor
            .run(async move |spawner| {
                let mut spawner_bundle = new_actor_spawner_bundle::<R>(
                    self.executor_name,
                    &spawner,
                    self.spawner_parameters,
                    self.spawner_context,
                );

                // return mailbox callback to the caller
                self.promise_resolver
                    .resolve(spawner_bundle.mailbox_promise)?;

                // start the [`ActorSpawner`] actor, this will block thread on the actor loop
                spawner_bundle.runner.run().await?;

                Result::<(), ExecutorError>::Ok(())
            })
            .await
    }
}
