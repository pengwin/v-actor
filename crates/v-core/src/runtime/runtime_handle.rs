use super::inner::Inner;
use super::{RuntimeConfig, RuntimeRef, RuntimeShutdownError};
use crate::{
    executor::registry::{ExecutorRegistry, ExecutorRegistryBuilder},
    registry::{RegistryBuilder, VirtualActorRegistry},
};
use std::{sync::Arc, time::Duration};

/// Runtime handle
pub struct Runtime {
    inner: Arc<Inner>,
}

impl Runtime {
    /// Create a new [`Runtime`]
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

    /// Creates a weak reference to the runtime
    #[must_use]
    pub fn weak(&self) -> RuntimeRef {
        RuntimeRef::new(&self.inner)
    }

    /// Shutdown the runtime
    ///
    /// # Errors
    ///
    /// Returns error if any step of shutdown failed
    /// See [`RuntimeShutdownResult`] for details
    pub async fn shutdown(&self, timeout: Duration) -> Result<(), RuntimeShutdownError> {
        self.inner.shutdown(timeout).await
    }
}

impl Default for Runtime {
    fn default() -> Self {
        Self::new(
            tracing::Span::current(),
            RuntimeConfig::default(),
            RegistryBuilder::default().build(),
            ExecutorRegistryBuilder::default().build(),
        )
    }
}
