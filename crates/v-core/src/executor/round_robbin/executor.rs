use std::{marker::PhantomData, time::Duration};

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{ActorParameters, ActorRunnerParameters},
    actor_runner::ActorBundlerFactory,
    context::{RequestContext, RuntimeContext},
    executor::{
        Executor, ExecutorError, ExecutorFactory, ExecutorHandle, ExecutorJoinHandle, ExecutorName,
        ResultFuture, WeakExecutorHandle,
        single_threaded::{SingleThreadedExecutorFactory, SingleThreadedExecutorParams},
    },
};

use super::{
    orchestrator_actor::RoundRobbinOrchestratorFactory, params::RoundRobbinExecutorParams,
};

/// A round-robbin executor.
///
/// Starts [`RoundRobbinExecutorParams::count`] threads and distributes actors among them.
pub struct RoundRobbinExecutor<R: AsyncRuntime> {
    _r: PhantomData<fn(R) -> R>,
    name: ExecutorName,
    factories: Vec<SingleThreadedExecutorFactory>,
    spawner_params: ActorParameters,
}

impl<R: AsyncRuntime> RoundRobbinExecutor<R> {
    /// Creates a new single-threaded executor.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the executor's thread
    /// * `stack_size` - The stack size of the executor's thread
    /// * `start_queue_limit` - The limit of the actors to start in the queue
    ///
    /// # Panics
    ///
    /// Panics if the count is less than 1.
    #[must_use]
    pub fn new(params: &RoundRobbinExecutorParams) -> Self {
        assert!(params.count > 0, "Count should be greater than 0");
        let mut factories = Vec::with_capacity(params.count);
        for i in 0..params.count {
            let factory = Self::create_st_factory(params, i);
            factories.push(factory);
        }
        Self {
            _r: PhantomData,
            name: params.name.clone(),
            factories,
            spawner_params: Self::create_spawner_params(params),
        }
    }

    fn create_bundler_factory(
        &self,
        executors: Vec<ExecutorHandle<R>>,
        request_context: &RequestContext<R>,
        runtime_context: &RuntimeContext<R>,
    ) -> ActorBundlerFactory<R, RoundRobbinOrchestratorFactory<R>> {
        let spawner_parameters = self.spawner_params.clone();
        let spawner_context = runtime_context.new_ctx(&spawner_parameters);
        let factory = RoundRobbinOrchestratorFactory::<R>::new(executors);
        let params = ActorRunnerParameters::new(spawner_parameters, factory);
        let bundle_factory =
            ActorBundlerFactory::<R, RoundRobbinOrchestratorFactory<R>>::new(params);
        bundle_factory.package_with_context(&self.name, request_context, spawner_context);
        bundle_factory
    }

    async fn start_inner(
        &self,
        request_context: &RequestContext<R>,
        runtime_context: &RuntimeContext<R>,
    ) -> Result<(ExecutorHandle<R>, ExecutorJoinHandle<R>), ExecutorError> {
        // start executors
        let mut executors = Vec::with_capacity(self.factories.len());

        let mut tuple: Option<(WeakExecutorHandle<R>, ExecutorJoinHandle<R>)> = None;

        for factory in &self.factories {
            let (executor, join_handle) = self
                .start_executor(factory, request_context, runtime_context)
                .await?;
            if tuple.is_none() && executor.name() == &self.name {
                tuple = Some((executor.downgrade(), join_handle));
            }
            executors.push(executor);
        }

        let Some((self_executor, join_handle)) = tuple else {
            return Err(ExecutorError::OtherError(
                "Count should be greater than 0 or first executor should have the same name"
                    .to_string(),
            ));
        };

        let first_executor = self_executor.upgrade().ok_or_else(|| {
            ExecutorError::OtherError("Executor handle was dropped unexpectedly".to_string())
        })?;

        let bundle_factory =
            self.create_bundler_factory(executors, request_context, runtime_context);

        // Start orchestrator on first executor
        let actor = first_executor
            .spawn(
                &self.name,
                &bundle_factory,
                request_context,
                runtime_context,
            )
            .await
            .map_err(|e| {
                ExecutorError::OtherError(format!("Failed to spawn orchestrator actor: {e}"))
            })?;

        Ok((ExecutorHandle::new(actor), join_handle))
    }

    async fn start_executor(
        &self,
        factory: &SingleThreadedExecutorFactory,
        request_context: &RequestContext<R>,
        runtime_context: &RuntimeContext<R>,
    ) -> Result<(ExecutorHandle<R>, ExecutorJoinHandle<R>), ExecutorError> {
        let executor = factory.create();
        let tuple = executor.start(request_context, runtime_context).await?;

        Ok(tuple)
    }

    const fn create_spawner_params(params: &RoundRobbinExecutorParams) -> ActorParameters {
        let mailbox_size = params.params.start_queue_limit;
        ActorParameters {
            mailbox_size,
            idle_timeout: None,
            gc_period: None,
            graceful_shutdown_timeout: Duration::from_secs(20),
            shutdown_timeout: Duration::from_secs(50),
        }
    }

    fn st_params(params: &RoundRobbinExecutorParams, index: usize) -> SingleThreadedExecutorParams {
        let executor_name: ExecutorName = if index == 0 {
            // use the same name for the first executor
            params.name.clone()
        } else {
            format!("{}-{}", params.name, index).into()
        };
        let mut params = params.params.clone();
        params.name = executor_name;
        params
    }

    fn create_st_factory(
        params: &RoundRobbinExecutorParams,
        index: usize,
    ) -> SingleThreadedExecutorFactory {
        let params = Self::st_params(params, index);
        SingleThreadedExecutorFactory::new(params)
    }
}

impl<R: AsyncRuntime> Executor<R> for RoundRobbinExecutor<R> {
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
