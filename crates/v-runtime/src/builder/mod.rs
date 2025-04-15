mod actor_registry_builder;

use crate::{actors::gc::register_gc_actor, v_runtime::VRuntime};
use actor_registry_builder::ActorRegistryBuilder;
use v_async_runtime::AsyncRuntime;
use v_core::{
    executor::{ExecutorName, SingleThreadedExecutorParams, registry::ExecutorRegistryBuilder},
    registry::RegistryBuilder,
};

/// V Runtime Builder
pub struct VRuntimeBuilder<R>
where
    R: AsyncRuntime,
{
    runtime_executor_name: ExecutorName,
    executor_registry: ExecutorRegistryBuilder<R>,
    actor_registry: RegistryBuilder<R>,
}

impl<R: AsyncRuntime> Default for VRuntimeBuilder<R> {
    fn default() -> Self {
        let runtime_executor_name = "V-Runtime::Executor";
        let runtime_executor_params = SingleThreadedExecutorParams {
            name: runtime_executor_name,
            ..Default::default()
        };

        let actor_registry = register_gc_actor(runtime_executor_name, RegistryBuilder::default());

        Self {
            runtime_executor_name,
            executor_registry: ExecutorRegistryBuilder::default()
                .register_single_threaded(runtime_executor_params),
            actor_registry,
        }
    }
}

impl<R> VRuntimeBuilder<R>
where
    R: AsyncRuntime,
{
    /// Registers actors for the given executor params
    #[must_use]
    pub fn with_executor_params<F>(
        self,
        params: SingleThreadedExecutorParams,
        configurator: F,
    ) -> Self
    where
        F: FnOnce(ActorRegistryBuilder<R>) -> ActorRegistryBuilder<R>,
    {
        let executor_name = params.name;
        let builder = ActorRegistryBuilder::new(executor_name, self.actor_registry);
        Self {
            runtime_executor_name: self.runtime_executor_name,
            executor_registry: self.executor_registry.register_single_threaded(params),
            actor_registry: configurator(builder).into(),
        }
    }

    /// Registers actors for the given executor params
    #[must_use]
    pub fn with_executor<F>(self, executor_name: ExecutorName, configurator: F) -> Self
    where
        F: FnOnce(ActorRegistryBuilder<R>) -> ActorRegistryBuilder<R>,
    {
        let params = SingleThreadedExecutorParams {
            name: executor_name,
            ..Default::default()
        };
        self.with_executor_params(params, configurator)
    }

    /// Build the [`VRuntime`]
    #[must_use]
    pub fn build(self) -> VRuntime<R> {
        VRuntime::new(self.executor_registry, self.actor_registry)
    }
}
