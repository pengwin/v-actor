use std::time::Duration;

use tracing::{Level, span};

use v_core::{
    actor::{ActorParameters, ActorRunnerParameters},
    executor::registry::ExecutorRegistryBuilder,
    registry::RegistryBuilder,
    runtime::{Runtime, RuntimeConfig, RuntimeRef, RuntimeShutdownError},
};

use crate::{
    NodeName,
    actors::node::{NodeActorFactory, NodeActorFactoryBuilder},
    builder::RUNTIME_EXECUTOR_NAME,
};

/// V-Actor Runtime
pub struct VRuntime {
    node_name: NodeName,
    inner: Runtime,
}

impl VRuntime {
    /// Create a new [`VRuntime`]
    #[must_use]
    pub fn new(
        node_name: NodeName,
        executor_registry: ExecutorRegistryBuilder,
        actor_registry: RegistryBuilder,
        names_collection: NodeActorFactoryBuilder,
    ) -> Self {
        let span = span!(Level::INFO, "v_runtime", node = node_name.as_str());
        let config = RuntimeConfig::default();
        names_collection.set_node_name(&node_name);
        let actor_registry = register_node_actor(actor_registry, names_collection);
        Self {
            node_name,
            inner: Runtime::new(
                span,
                config,
                actor_registry.build(),
                executor_registry.build(),
            ),
        }
    }

    /// Returns the name of the node
    #[must_use]
    pub fn name(&self) -> &NodeName {
        &self.node_name
    }

    /// Shutdown the runtime
    ///
    /// # Errors
    ///
    /// Returns error if any step of shutdown failed
    pub async fn shutdown(&self, timeout: Duration) -> Result<(), RuntimeShutdownError> {
        self.inner.shutdown(timeout).await
    }

    /// Returns a weak reference to the runtime
    #[must_use]
    pub fn weak(&self) -> RuntimeRef {
        self.inner.weak()
    }
}

fn register_node_actor(
    builder: RegistryBuilder,
    names_collection: NodeActorFactoryBuilder,
) -> RegistryBuilder {
    let actor_parameters = ActorParameters {
        gc_period: None,
        mailbox_size: 1024,
        idle_timeout: None,
        ..Default::default()
    };
    let params = ActorRunnerParameters::<NodeActorFactory> {
        parameters: actor_parameters,
        placement_strategy: None,
        factory: names_collection.into(),
    };
    builder.register_with_parameters(RUNTIME_EXECUTOR_NAME.clone(), params, None)
}
