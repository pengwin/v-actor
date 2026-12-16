use std::time::Duration;

use futures_lite::FutureExt;

use v_async_runtime::{AsyncRuntime, LocalSetExecutor, ThreadExecutor};

use crate::{
    DefaultRuntime,
    actor::{Actor, ActorParameters},
    actor_task::{ActorSpawner, ActorTaskHandle, VirtualActorSpawner, new_actor_spawner_ctx},
    context::{ActorContext, ActorWithContext, RequestContext},
    executor::{
        Executor, ExecutorError, ExecutorHandle, ExecutorJoinHandle, ExecutorName, ResultFuture,
    },
    runtime::RuntimeRef,
};

use super::params::SingleThreadedExecutorParams;

/// A single-threaded executor for running virtual actors.
pub struct SingleThreadedExecutor {
    params: SingleThreadedExecutorParams,
}

impl SingleThreadedExecutor {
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
        request_context: &RequestContext,
        runtime_ref: &RuntimeRef,
    ) -> Result<(ExecutorHandle, ExecutorJoinHandle), ExecutorError> {
        let timeout = runtime_ref.task_start_timeout();

        let spawner_parameters = self.create_spawner_params();
        let spawner_context =
            ActorSpawner::new_ctx(&self.params.name, &spawner_parameters, runtime_ref);

        let weak_spawner_ctx = spawner_context.downgrade();

        let thread_executor =
            DefaultRuntime::new_thread_executor(&self.params.name.0, self.params.stack_size);

        let spawner_loop = SpawnerLoop {
            executor_name: self.params.name.clone(),
            spawner_context,
            spawner_parameters,
            request_context: request_context.clone(),
        };
        let join_handle = thread_executor.start(move || spawner_loop.run())?;

        let mut join_handle = ExecutorJoinHandle::new(join_handle);

        let wait_for_start = async {
            let res = weak_spawner_ctx.wait_for_start().await;
            if res {
                Ok(v_verified_core::executor_start::ExecutorStartEvent::ActorStarted)
            } else {
                Ok(v_verified_core::executor_start::ExecutorStartEvent::ActorContextDropped)
            }
        };

        let poll_interval = Duration::from_millis(5);

        let wait_thread = async {
            // Wait for the executor to finish to ensure that it's started without errors
            // and ready to receive messages.
            let is_finished = join_handle.wait_for_finish(poll_interval, timeout).await;
            if !is_finished {
                return Ok(v_verified_core::executor_start::ExecutorStartEvent::PollTimedOut);
            }

            let wait_res = join_handle.wait(timeout).await;
            match wait_res {
                Some(Ok(())) => {
                    Ok(v_verified_core::executor_start::ExecutorStartEvent::ThreadFinishedOk)
                }
                Some(Err(err)) => Err(err),
                None => Ok(v_verified_core::executor_start::ExecutorStartEvent::JoinTimedOut),
            }
        };

        let start_event = wait_for_start.or(wait_thread).await?;
        match v_verified_core::executor_start::decide_executor_start(start_event) {
            v_verified_core::executor_start::ExecutorStartDecision::Started => {}
            v_verified_core::executor_start::ExecutorStartDecision::StartWaitTimeout => {
                return Err(ExecutorError::ActorStartWaitTimeout);
            }
            v_verified_core::executor_start::ExecutorStartDecision::ThreadFinishedWithoutErrors => {
                return Err(ExecutorError::ExecutorThreadFinishedWithoutErrors);
            }
            v_verified_core::executor_start::ExecutorStartDecision::ThreadFailed => {
                return Err(ExecutorError::ActorStartWaitTimeout);
            }
        }

        let spawner_handle = ActorTaskHandle::without_task(
            self.params.name.clone(),
            ActorSpawner::name(),
            weak_spawner_ctx,
        );
        let handle = ExecutorHandle::new(spawner_handle);

        Ok((handle, join_handle))
    }
}

impl Executor for SingleThreadedExecutor {
    fn start<'async_trait>(
        &'async_trait self,
        request_context: &'async_trait RequestContext,
        context: &'async_trait RuntimeRef,
    ) -> ResultFuture<'async_trait>
    where
        Self: 'async_trait,
    {
        Box::pin(self.start_inner(request_context, context))
    }
}

struct SpawnerLoop {
    executor_name: ExecutorName,
    spawner_context: ActorContext<VirtualActorSpawner>,
    spawner_parameters: ActorParameters,
    request_context: RequestContext,
}

impl SpawnerLoop {
    async fn run(self) -> Result<(), ExecutorError> {
        let lt_executor = <DefaultRuntime as AsyncRuntime>::LocalSetExecutor::default();
        // start local set executor on the executor's thread
        lt_executor
            .run(async move |spawner| {
                let mut spawner_ctx = new_actor_spawner_ctx(
                    &self.executor_name,
                    &spawner,
                    self.spawner_parameters,
                    &self.request_context,
                    self.spawner_context,
                );

                // start the [`ActorSpawner`] actor, this will block thread on the actor loop
                spawner_ctx.runner.run().await?;

                Result::<(), ExecutorError>::Ok(())
            })
            .await
    }
}
