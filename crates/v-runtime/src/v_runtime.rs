use std::{sync::Arc, time::Duration};

use tracing::{Level, span};
use v_async_runtime::AsyncRuntime;
use v_core::{
    address::LocalActorAddress,
    context::RuntimeContext,
    executor::registry::{ExecutorRegistry, ExecutorRegistryBuilder},
    registry::{ActorActivationError, RegistryBuilder, VirtualActorRegistry},
    utils::TasksLocalSet,
    virtual_actor::VirtualActor,
};

use crate::NodeName;

/// V-Actor Runtime
pub struct VRuntime<R: AsyncRuntime> {
    inner: Arc<InnerRuntime<R>>,
}

impl<R: AsyncRuntime> Clone for VRuntime<R> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<R: AsyncRuntime> VRuntime<R> {
    /// Create a new [`VRuntime`]
    #[must_use]
    pub fn new(
        node_name: NodeName,
        executor_registry: ExecutorRegistryBuilder<R>,
        actor_registry: RegistryBuilder<R>,
    ) -> Self {
        let executor_registry = executor_registry.build();
        let actor_registry = actor_registry.build();
        let span = span!(Level::INFO, "v_runtime", node = node_name.as_str());
        let ctx = RuntimeContext::new(span, &actor_registry, &executor_registry);
        Self {
            inner: Arc::new(InnerRuntime {
                name: node_name,
                ctx,
                actor_registry,
                executor_registry,
            }),
        }
    }

    /// Returns a locally activated actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub fn local_addr<A>(&self, id: &A::Id) -> Result<LocalActorAddress<R, A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        self.inner.ctx.local_addr::<A>(id)
    }

    /// Shutdown the runtime
    #[tracing::instrument(parent = self.inner.ctx.span(), skip(self))]
    pub async fn shutdown(&self, timeout: Duration) {
        self.graceful_shutdown_actors(timeout).await;
        self.graceful_shutdown_executors(timeout).await;

        self.inner.ctx.ct().cancel();
        self.wait_shutdown(timeout).await;
        self.wait_executor_shutdown(timeout).await;
    }

    /// Gracefully shuts down all actors
    #[tracing::instrument(parent = self.inner.ctx.span(), skip(self))]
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

    #[tracing::instrument(parent = self.inner.ctx.span(), skip(self))]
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

struct InnerRuntime<R: AsyncRuntime> {
    name: NodeName,
    ctx: RuntimeContext<R>,
    actor_registry: VirtualActorRegistry<R>,
    executor_registry: ExecutorRegistry<R>,
}
