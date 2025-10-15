mod actor_registry_builder;

use crate::{NodeName, actors::node::NodeActorFactoryBuilder, v_runtime::VRuntime};
pub use actor_registry_builder::ActorRegistryBuilder;
use v_core::{
    executor::{
        BoxedExecutorFactory, ExecutorName, name_literal, registry::ExecutorRegistryBuilder,
    },
    registry::RegistryBuilder,
    transport::TransportEndpoint,
};

pub static RUNTIME_EXECUTOR_NAME: ExecutorName = name_literal!("V-Runtime::Executor");

/// V Runtime Builder
pub struct VRuntimeBuilder {
    executor_registry: ExecutorRegistryBuilder,
    actor_registry: RegistryBuilder,
    names_collection: NodeActorFactoryBuilder,
}

impl Default for VRuntimeBuilder {
    fn default() -> Self {
        let executor_registry =
            ExecutorRegistryBuilder::default().register(RUNTIME_EXECUTOR_NAME.clone());
        let actor_registry = RegistryBuilder::default();
        let names_collection = NodeActorFactoryBuilder::default();
        Self {
            executor_registry,
            actor_registry,
            names_collection,
        }
    }
}

impl VRuntimeBuilder {
    /// Registers actors for the given executor factory
    #[must_use]
    pub fn with_executor<F, C>(self, executor_factory: F, configurator: C) -> Self
    where
        F: Into<BoxedExecutorFactory>,
        C: FnOnce(ActorRegistryBuilder) -> ActorRegistryBuilder,
    {
        let factory = executor_factory.into();
        let executor_name = factory.name();
        let builder =
            ActorRegistryBuilder::new(executor_name, self.actor_registry, &self.names_collection);
        Self {
            executor_registry: self.executor_registry.register(factory),
            actor_registry: configurator(builder).into(),
            names_collection: self.names_collection,
        }
    }

    /// Registers actors for the given executor factory
    #[must_use]
    pub fn add_transport<E: Into<TransportEndpoint>>(self, endpoint: E) -> Self {
        let endpoint = endpoint.into();
        self.names_collection.register_endpoint(endpoint);
        self
    }

    /// Build the [`VRuntime`]
    #[must_use]
    pub fn build<N>(self, name: N) -> VRuntime
    where
        N: Into<NodeName>,
    {
        VRuntime::new(
            name.into(),
            self.executor_registry,
            self.actor_registry,
            self.names_collection,
        )
    }
}
