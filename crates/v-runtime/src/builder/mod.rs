mod actor_registry_builder;

use crate::v_runtime::VRuntime;
pub use actor_registry_builder::ActorRegistryBuilder;
use v_async_runtime::AsyncRuntime;
use v_core::{
    executor::{BoxedExecutorFactory, ExecutorName, registry::ExecutorRegistryBuilder},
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
        Self {
            runtime_executor_name,
            executor_registry: ExecutorRegistryBuilder::default().register(runtime_executor_name),
            actor_registry: RegistryBuilder::default(),
        }
    }
}

impl<R> VRuntimeBuilder<R>
where
    R: AsyncRuntime,
{
    /// Registers actors for the given executor factory
    #[must_use]
    pub fn with_executor<F, C>(self, executor_factory: F, configurator: C) -> Self
    where
        F: Into<BoxedExecutorFactory<R>>,
        C: FnOnce(ActorRegistryBuilder<R>) -> ActorRegistryBuilder<R>,
    {
        let factory = executor_factory.into();
        let executor_name = factory.name();
        let builder = ActorRegistryBuilder::new(
            executor_name,
            self.runtime_executor_name,
            self.actor_registry,
        );
        Self {
            runtime_executor_name: self.runtime_executor_name,
            executor_registry: self.executor_registry.register(factory),
            actor_registry: configurator(builder).into(),
        }
    }

    /// Build the [`VRuntime`]
    #[must_use]
    pub fn build(self) -> VRuntime<R> {
        VRuntime::new(self.executor_registry, self.actor_registry)
    }
}
