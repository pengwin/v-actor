#![allow(missing_docs)]

use std::time::Duration;

use v_core::{
    context::{RuntimeConfig, RuntimeHandle},
    executor::registry::ExecutorRegistry,
    registry::VirtualActorRegistry,
    utils::{CancellationHandle, CancellationToken, TasksLocalSet},
};

/// A test implementation of the [`RuntimeHandle`] trait to be used in unit tests.
pub struct TestRuntimeHandle {
    span: tracing::Span,
    config: RuntimeConfig,
    ch: CancellationHandle,
    ct: CancellationToken,
    actor_registry: VirtualActorRegistry,
    executor_registry: ExecutorRegistry,
}

impl TestRuntimeHandle {
    /// Creates a new test runtime handle with the given actor and executor registries.
    pub fn new(actor_registry: VirtualActorRegistry, executor_registry: ExecutorRegistry) -> Self {
        let ch = CancellationHandle::default();
        let ct = ch.cancellation_token();
        Self {
            span: tracing::span!(tracing::Level::INFO, "test"),
            config: RuntimeConfig::default(),
            ch,
            ct,
            actor_registry,
            executor_registry,
        }
    }

    /// Cancels the runtime.
    pub fn cancel(&self) {
        self.ch.cancel();
    }

    /// Cleans up the runtime by gracefully shutting down all actors and executors.
    /// 
    /// # Panics
    /// 
    /// Panics if any actor or executor fails to shut down within the timeout period.
    #[allow(clippy::future_not_send)]
    pub async fn cleanup(&self) {
        let timeout = Duration::from_secs(1);
        let mut waiters = TasksLocalSet::new(timeout);
        self.actor_registry.graceful_shutdown(&mut waiters);
        let res = waiters.wait().await;
        assert!(
            res.timed_out == 0,
            "Timed out actors graceful shutdown {res:?}"
        );
        self.cancel();

        let res = self.executor_registry.wait_shutdown(timeout).await;
        assert!(res.timed_out == 0, "Timed out executors shutdown {res:?}");
    }
}

impl RuntimeHandle for TestRuntimeHandle {
    fn span(&self) -> &tracing::Span {
        &self.span
    }

    fn config(&self) -> &RuntimeConfig {
        &self.config
    }

    fn ct(&self) -> &CancellationToken {
        &self.ct
    }

    fn actor_registry(&self) -> &VirtualActorRegistry {
        &self.actor_registry
    }

    fn executor_registry(&self) -> &ExecutorRegistry {
        &self.executor_registry
    }
}
