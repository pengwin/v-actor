use crate::{
    context::RuntimeConfig, executor::registry::ExecutorRegistry, registry::VirtualActorRegistry,
    utils::CancellationToken,
};

/// Trait to implement runtime handle
pub trait RuntimeHandle: Send + Sync {
    /// Tracing span for the runtime
    fn span(&self) -> &tracing::Span;
    /// Runtime configuration
    fn config(&self) -> &RuntimeConfig;
    /// Runtime cancellation token
    fn ct(&self) -> &CancellationToken;
    /// Actor registry
    fn actor_registry(&self) -> &VirtualActorRegistry;
    /// Executor registry
    fn executor_registry(&self) -> &ExecutorRegistry;
}
