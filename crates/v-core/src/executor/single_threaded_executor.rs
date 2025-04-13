use std::time::Duration;

use futures_lite::{
    FutureExt,
    future::{Boxed, BoxedLocal},
};
use v_async_runtime::{AsyncRuntime, LocalSetExecutor, ThreadExecutor};

use crate::{
    actor::ActorParameters,
    actor_handle::ActorHandle,
    actor_runner::{VirtualActorSpawner, new_actor_spawner_bundle},
    context::{ActorContext, RuntimeContext},
    utils::{Promise, PromiseResolver},
    virtual_actor::VirtualActor,
};

use super::{
    Executor, ExecutorError, ExecutorHandle, ExecutorJoinHandle, ExecutorName,
    types::SpawnerMailboxPromise,
};

/// Parameters for the [`SingleThreadedExecutor`].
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
    inner: Option<Inner<R>>,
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
            inner: Some(Inner::new(
                params.name,
                params.stack_size,
                params.start_queue_limit,
            )),
        }
    }
}

impl<R: AsyncRuntime> Executor<R> for SingleThreadedExecutor<R> {
    fn start(
        &mut self,
        context: &RuntimeContext<R>,
    ) -> Boxed<Result<(ExecutorHandle<R>, ExecutorJoinHandle<R>), ExecutorError>> {
        let Some(inner) = self.inner.take() else {
            panic!("Executor already started");
        };
        let ctx = context.clone();
        inner.start(ctx)
    }
}

/// A single-threaded executor for running virtual actors.
struct Inner<R: AsyncRuntime> {
    executor_name: ExecutorName,
    thread_executor: R::ThreadExecutor,
    spawner_parameters: ActorParameters,
}

impl<R: AsyncRuntime> Inner<R> {
    /// Creates a new single-threaded executor.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the executor's thread
    /// * `stack_size` - The stack size of the executor's thread
    /// * `start_queue_limit` - The limit of the actors to start in the queue
    #[must_use]
    pub fn new(name: ExecutorName, stack_size: Option<usize>, start_queue_limit: usize) -> Self {
        Self {
            executor_name: name,
            thread_executor: R::new_thread_executor(name, stack_size),
            spawner_parameters: ActorParameters {
                mailbox_size: start_queue_limit,
                idle_timeout: None,
                gc_period: None,
                graceful_shutdown_timeout: Duration::from_secs(20),
                shutdown_timeout: Duration::from_secs(50),
            },
        }
    }

    async fn start_inner(
        self,
        runtime_context: RuntimeContext<R>,
    ) -> Result<(ExecutorHandle<R>, ExecutorJoinHandle<R>), ExecutorError> {
        // promise of promise, because we need to wait for thread to start and then actor task to start
        let (promise_resolver, promise) = Promise::<R, SpawnerMailboxPromise<R>>::new();

        let executor_name = self.executor_name;

        let poll_interval = Duration::from_millis(5);
        let timeout = runtime_context.config().task_start_timeout;

        let spawner_context = runtime_context.new_actor_ctx(
            <VirtualActorSpawner as VirtualActor>::name(),
            &self.spawner_parameters,
        );
        let weak_ctx = spawner_context.downgrade(); // clone to use it inside thread

        let spawner_parameters = self.spawner_parameters.clone();
        let join_handle = self.thread_executor.start(move || {
            Self::thread_inner_boxed(
                executor_name,
                spawner_context,
                spawner_parameters,
                promise_resolver,
            )
        })?;

        let mut join_handle = ExecutorJoinHandle::new(join_handle);

        let mailbox_promise = async {
            // wait for both executor thread and task to start
            let spawner_mailbox = promise.wait().await?.wait().await?;

            Result::<_, ExecutorError>::Ok(Some(spawner_mailbox))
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

        let spawner_handle = ActorHandle::without_task(spawner_mailbox, weak_ctx);
        let handle = ExecutorHandle::new(spawner_handle);

        Ok((handle, join_handle))
    }

    pub fn start(self, context: RuntimeContext<R>) -> super::ResultFuture<R> {
        Box::pin(async move { self.start_inner(context).await })
    }

    fn thread_inner_boxed(
        executor_name: ExecutorName,
        spawner_context: ActorContext<R>,
        spawner_parameters: ActorParameters,
        promise_resolver: PromiseResolver<R, SpawnerMailboxPromise<R>>,
    ) -> BoxedLocal<Result<(), ExecutorError>> {
        Self::thread_inner(
            executor_name,
            spawner_context,
            spawner_parameters,
            promise_resolver,
        )
        .boxed_local()
    }

    async fn thread_inner(
        executor_name: ExecutorName,
        spawner_context: ActorContext<R>,
        spawner_parameters: ActorParameters,
        promise_resolver: PromiseResolver<R, SpawnerMailboxPromise<R>>,
    ) -> Result<(), ExecutorError> {
        let lt_executor = R::new_local_set_executor();
        // start local set executor on the executor's thread
        lt_executor
            .run(async move |spawner| {
                let mut spawner_bundle = new_actor_spawner_bundle::<R>(
                    executor_name,
                    &spawner,
                    spawner_context,
                    spawner_parameters,
                );

                // return mailbox callback to the caller
                promise_resolver.resolve(spawner_bundle.mailbox_promise)?;

                // start the [`ActorSpawner`] actor, this will block thread on the actor loop
                spawner_bundle.runner.run().await?;

                Result::<(), ExecutorError>::Ok(())
            })
            .await
    }
}
