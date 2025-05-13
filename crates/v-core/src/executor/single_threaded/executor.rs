use std::{marker::PhantomData, time::Duration};

use futures_lite::FutureExt;

use v_async_runtime::{AsyncRuntime, LocalSetExecutor, ThreadExecutor};

use crate::{
    actor::{Actor, ActorParameters},
    actor_handle::ActorHandle,
    actor_runner::{ActorSpawner, new_actor_spawner_bundle},
    context::{Context, RequestContext, RuntimeContext},
    executor::{
        Executor, ExecutorError, ExecutorHandle, ExecutorJoinHandle, ExecutorName, ResultFuture,
        types::SpawnerContextPromise,
    },
    utils::{Promise, PromiseResolver},
};

use super::params::SingleThreadedExecutorParams;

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
        request_context: &RequestContext<R>,
        runtime_context: &RuntimeContext<R>,
    ) -> Result<(ExecutorHandle<R>, ExecutorJoinHandle<R>), ExecutorError> {
        // promise of promise, because we need to wait for thread to start and then actor task to start
        let (promise_resolver, promise) = Promise::<R, SpawnerContextPromise<R>>::new();

        let spawner_parameters = self.create_spawner_params();
        let spawner_context = runtime_context.new_ctx(&spawner_parameters);

        let thread_executor = DefaultRuntime::new_thread_executor(&self.params.name.0, self.params.stack_size);

        let spawner_loop = SpawnerLoop::<R> {
            executor_name: self.params.name.clone(),
            spawner_context,
            spawner_parameters,
            promise_resolver,
            request_context: request_context.clone(),
        };
        let join_handle = thread_executor.start(move || spawner_loop.run())?;

        let mut join_handle = ExecutorJoinHandle::new(join_handle);

        let weak_ctx_promise = async {
            // wait for both executor thread and task to start
            let spawner_weak_ctx = promise.wait().await?.wait().await?;

            Result::<_, ExecutorError>::Ok(Some(spawner_weak_ctx))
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

        let weak_ctx = weak_ctx_promise
            .or(wait_thread)
            .await?
            .ok_or(ExecutorError::ActorMailboxWaitTimeout)?;

        let spawner_handle = ActorHandle::without_task(
            self.params.name.clone(),
            ActorSpawner::<R>::name(),
            weak_ctx,
        );
        let handle = ExecutorHandle::new(spawner_handle);

        Ok((handle, join_handle))
    }
}

impl<R: AsyncRuntime> Executor<R> for SingleThreadedExecutor<R> {
    fn start<'async_trait>(
        &'async_trait self,
        request_context: &'async_trait RequestContext<R>,
        context: &'async_trait RuntimeContext<R>,
    ) -> ResultFuture<'async_trait, R>
    where
        Self: 'async_trait,
    {
        Box::pin(self.start_inner(request_context, context))
    }
}

struct SpawnerLoop<R: AsyncRuntime> {
    executor_name: ExecutorName,
    spawner_context: Context<R>,
    spawner_parameters: ActorParameters,
    request_context: RequestContext<R>,
    promise_resolver: PromiseResolver<R, SpawnerContextPromise<R>>,
}

impl<R: AsyncRuntime> SpawnerLoop<R> {
    async fn run(self) -> Result<(), ExecutorError> {
        let lt_executor = DefaultRuntime::LocalSetExecutor::default();
        // start local set executor on the executor's thread
        lt_executor
            .run(async move |spawner| {
                let mut spawner_bundle = new_actor_spawner_bundle::<R>(
                    &self.executor_name,
                    &spawner,
                    self.spawner_parameters,
                    &self.request_context,
                    self.spawner_context,
                );

                // return mailbox callback to the caller
                self.promise_resolver.resolve(spawner_bundle.ctx_promise)?;

                // start the [`ActorSpawner`] actor, this will block thread on the actor loop
                spawner_bundle.runner.run().await?;

                Result::<(), ExecutorError>::Ok(())
            })
            .await
    }
}
