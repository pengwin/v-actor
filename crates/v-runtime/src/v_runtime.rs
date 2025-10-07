use std::time::Duration;

use tracing::{Level, span};

use v_core::{
    context::Handle,
    executor::registry::ExecutorRegistryBuilder,
    registry::RegistryBuilder,
    runtime::{RuntimeConfig, RuntimeContext, RuntimeHandle},
};

use crate::NodeName;

/// V-Actor Runtime
pub struct VRuntime {
    node_name: NodeName,
    inner: RuntimeHandle,
}

impl VRuntime {
    /// Create a new [`VRuntime`]
    #[must_use]
    pub fn new(
        node_name: NodeName,
        executor_registry: ExecutorRegistryBuilder,
        actor_registry: RegistryBuilder,
    ) -> Self {
        let span = span!(Level::INFO, "v_runtime", node = node_name.as_str());
        let config = RuntimeConfig::default();
        Self {
            node_name,
            inner: RuntimeHandle::new(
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
    pub async fn shutdown(&self, timeout: Duration) {
        self.inner.shutdown(timeout).await;
    }
}

impl Handle for VRuntime {
    type Context = RuntimeContext;

    fn create_context(&self) -> Self::Context {
        self.inner.create_context()
    }
}
