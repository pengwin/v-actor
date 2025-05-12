mod actor_registry_builder;

use crate::{NodeName, v_runtime::VRuntime};
pub use actor_registry_builder::ActorRegistryBuilder;
use v_async_runtime::AsyncRuntime;
use v_core::{
    executor::{
        BoxedExecutorFactory, ExecutorName, name_literal, registry::ExecutorRegistryBuilder,
    },
    registry::RegistryBuilder,
};

pub static RUNTIME_EXECUTOR_NAME: ExecutorName = name_literal!("V-Runtime::Executor");

/// V Runtime Builder
pub struct VRuntimeBuilder<R>
where
    R: AsyncRuntime,
{
    executor_registry: ExecutorRegistryBuilder<R>,
    actor_registry: RegistryBuilder<R>,
}

impl<R: AsyncRuntime> Default for VRuntimeBuilder<R> {
    fn default() -> Self {
        Self {
            executor_registry: ExecutorRegistryBuilder::default()
                .register(RUNTIME_EXECUTOR_NAME.clone()),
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
        let builder = ActorRegistryBuilder::new(executor_name.clone(), self.actor_registry);
        Self {
            executor_registry: self.executor_registry.register(factory),
            actor_registry: configurator(builder).into(),
        }
    }

    /// Build the [`VRuntime`]
    #[must_use]
    pub fn build<N>(self, name: N) -> VRuntime<R>
    where
        N: Into<NodeName>,
    {
        VRuntime::new(name.into(), self.executor_registry, self.actor_registry)
    }
}
