#![allow(missing_docs)]

use v_core::{
    context::{RuntimeConfig, RuntimeHandle},
    executor::registry::ExecutorRegistry,
    registry::VirtualActorRegistry,
    utils::{CancellationHandle, CancellationToken},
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

impl Drop for TestRuntimeHandle {
    fn drop(&mut self) {
        self.ch.cancel();
    }
}
