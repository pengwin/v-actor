use std::{sync::Arc, time::Duration};

use tracing::{Level, span};

use v_core::{
    context::{Handle, RuntimeConfig, RuntimeContext, RuntimeHandle},
    executor::registry::{ExecutorRegistry, ExecutorRegistryBuilder},
    registry::{RegistryBuilder, VirtualActorRegistry},
    utils::{CancellationHandle, CancellationToken, TasksLocalSet},
};

use crate::NodeName;

/// V-Actor Runtime
pub struct VRuntime {
    inner: Arc<InnerRuntime>,
}

impl Clone for VRuntime {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl VRuntime {
    /// Create a new [`VRuntime`]
    #[must_use]
    pub fn new(
        node_name: NodeName,
        executor_registry: ExecutorRegistryBuilder,
        actor_registry: RegistryBuilder,
    ) -> Self {
        let executor_registry = executor_registry.build();
        let actor_registry = actor_registry.build();
        let span = span!(Level::INFO, "v_runtime", node = node_name.as_str());
        let ch = CancellationHandle::default();
        let ct = ch.cancellation_token();
        Self {
            inner: Arc::new(InnerRuntime {
                span,
                ch,
                ct,
                name: node_name,
                config: RuntimeConfig::default(),
                actor_registry,
                executor_registry,
            }),
        }
    }

    /// Shutdown the runtime
    #[tracing::instrument(parent = self.inner.span(), skip(self))]
    pub async fn shutdown(&self, timeout: Duration) {
        self.graceful_shutdown_actors(timeout).await;
        self.graceful_shutdown_executors(timeout).await;

        self.inner.ch.cancel();
        self.wait_shutdown(timeout).await;
        self.wait_executor_shutdown(timeout).await;
    }

    /// Gracefully shuts down all actors
    #[tracing::instrument(parent = self.inner.span(), skip(self))]
    async fn graceful_shutdown_actors(&self, timeout: Duration) -> bool {
        let mut local_set = TasksLocalSet::new(timeout);
        self.inner.actor_registry.graceful_shutdown(&mut local_set);
        let result = local_set.wait().await;
        if result.timed_out > 0 {
            tracing::error!(
                "Unable to gracefully shutdown all actors. {}/{} tasks are timed out",
                result.timed_out,
                result.total
            );
            return false;
        }
        tracing::debug!("{} actors are gracefully shutdown", result.total);
        true
    }

    #[tracing::instrument(parent = self.inner.span(), skip(self))]
    async fn graceful_shutdown_executors(&self, timeout: Duration) -> bool {
        let mut local_set = TasksLocalSet::new(timeout);
        self.inner
            .executor_registry
            .graceful_shutdown(&mut local_set);
        let result = local_set.wait().await;
        if result.timed_out > 0 {
            tracing::error!(
                "Unable to gracefully shutdown all actors. {}/{} tasks are timed out",
                result.timed_out,
                result.total
            );
            return false;
        }
        tracing::debug!("{} executors are gracefully shutdown", result.total);
        true
    }

    /// Wait actors for shutdown
    async fn wait_shutdown(&self, timeout: Duration) -> bool {
        let mut local_set = TasksLocalSet::new(timeout);
        self.inner
            .actor_registry
            .wait_shutdown(&mut local_set, timeout);
        let result = local_set.wait().await;
        if result.timed_out > 0 {
            tracing::error!(
                "Unable to gracefully shutdown all actors. {}/{} tasks are timed out",
                result.timed_out,
                result.total
            );
            return false;
        }
        true
    }

    /// Wait actors for shutdown
    async fn wait_executor_shutdown(&self, timeout: Duration) -> bool {
        let result = self.inner.executor_registry.wait_shutdown(timeout).await;
        if result.timed_out > 0 {
            tracing::error!(
                "Unable to gracefully shutdown all executors. {}/{} tasks are timed out",
                result.timed_out,
                result.total
            );
            return false;
        }
        true
    }

    /// Returns the name of the node
    #[must_use]
    pub fn name(&self) -> &NodeName {
        &self.inner.name
    }
}

impl Handle for VRuntime {
    type Context = RuntimeContext;
    
    fn create_context(&self) -> Self::Context {
        RuntimeContext::new(&self.inner)
    }
}

struct InnerRuntime {
    span: tracing::Span,
    name: NodeName,
    config: RuntimeConfig,
    actor_registry: VirtualActorRegistry,
    executor_registry: ExecutorRegistry,
    ch: CancellationHandle,
    ct: CancellationToken,
}  

impl RuntimeHandle for InnerRuntime {
    fn span(&self) -> &tracing::Span {
        &self.span
    }

    fn ct(&self) -> &CancellationToken {
        &self.ct
    }

    fn config(&self) -> &v_core::context::RuntimeConfig {
        &self.config
    }

    fn actor_registry(&self) -> &VirtualActorRegistry {
        &self.actor_registry
    }

    fn executor_registry(&self) -> &ExecutorRegistry {
        &self.executor_registry
    }
}
