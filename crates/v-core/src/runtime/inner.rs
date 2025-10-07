use std::time::Duration;

use crate::{
    executor::registry::ExecutorRegistry,
    registry::VirtualActorRegistry,
    utils::{CancellationHandle, CancellationToken, TasksLocalSet},
};

use super::config::RuntimeConfig;

/// Runtime handle
pub struct Inner {
    span: tracing::Span,
    config: RuntimeConfig,
    actor_registry: VirtualActorRegistry,
    executor_registry: ExecutorRegistry,
    ch: CancellationHandle,
    ct: CancellationToken,
}

impl Inner {
    #[must_use]
    pub fn new(
        span: tracing::Span,
        config: RuntimeConfig,
        actor_registry: VirtualActorRegistry,
        executor_registry: ExecutorRegistry,
    ) -> Self {
        let ch = CancellationHandle::default();
        let ct = ch.cancellation_token();
        Self {
            span,
            config,
            actor_registry,
            executor_registry,
            ch,
            ct,
        }
    }

    pub fn span(&self) -> &tracing::Span {
        &self.span
    }

    pub fn ct(&self) -> &CancellationToken {
        &self.ct
    }

    pub fn config(&self) -> &RuntimeConfig {
        &self.config
    }

    pub fn actor_registry(&self) -> &VirtualActorRegistry {
        &self.actor_registry
    }

    pub fn executor_registry(&self) -> &ExecutorRegistry {
        &self.executor_registry
    }

    /// Shutdown the runtime
    #[tracing::instrument(parent = &self.span, skip(self))]
    pub async fn shutdown(&self, timeout: Duration) {
        self.graceful_shutdown_actors(timeout).await;
        self.graceful_shutdown_executors(timeout).await;

        self.ch.cancel();
        self.wait_shutdown(timeout).await;
        self.wait_executor_shutdown(timeout).await;
    }

    /// Gracefully shuts down all actors
    #[tracing::instrument(parent = &self.span, skip(self))]
    async fn graceful_shutdown_actors(&self, timeout: Duration) -> bool {
        let mut local_set = TasksLocalSet::new(timeout);
        self.actor_registry.graceful_shutdown(&mut local_set);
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

    #[tracing::instrument(parent = &self.span, skip(self))]
    async fn graceful_shutdown_executors(&self, timeout: Duration) -> bool {
        let mut local_set = TasksLocalSet::new(timeout);
        self.executor_registry.graceful_shutdown(&mut local_set);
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
        self.actor_registry.wait_shutdown(&mut local_set, timeout);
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
        let result = self.executor_registry.wait_shutdown(timeout).await;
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
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.ch.cancel();
    }
}
