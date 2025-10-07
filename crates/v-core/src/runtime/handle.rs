use std::{sync::Arc, time::Duration};

use crate::{
    context::Handle,
    executor::registry::{ExecutorRegistry, ExecutorRegistryBuilder},
    registry::{RegistryBuilder, VirtualActorRegistry},
};

use super::{config::RuntimeConfig, context::RuntimeContext, inner::Inner};

/// Runtime handle
pub struct RuntimeHandle {
    inner: Arc<Inner>,
}

impl RuntimeHandle {
    /// Create a new [`RuntimeHandle`]
    #[must_use]
    pub fn new(
        span: tracing::Span,
        config: RuntimeConfig,
        actor_registry: VirtualActorRegistry,
        executor_registry: ExecutorRegistry,
    ) -> Self {
        let inner = Inner::new(span, config, actor_registry, executor_registry);
        Self {
            inner: Arc::new(inner),
        }
    }

    /// Tracing span for the runtime
    #[must_use]
    pub fn span(&self) -> &tracing::Span {
        self.inner.span()
    }

    /// Shutdown the runtime
    pub async fn shutdown(&self, timeout: Duration) {
        self.inner.shutdown(timeout).await;
    }
}

impl Default for RuntimeHandle {
    fn default() -> Self {
        Self::new(
            tracing::Span::current(),
            RuntimeConfig::default(),
            RegistryBuilder::default().build(),
            ExecutorRegistryBuilder::default().build(),
        )
    }
}

impl Handle for RuntimeHandle {
    type Context = RuntimeContext;

    fn create_context(&self) -> Self::Context {
        RuntimeContext::new(&self.inner)
    }
}
