use std::{sync::Arc, time::Duration};

use crate::{
    actor_handle::WeakActorHandle,
    address::{ActorAddress, LocalActorAddress},
    context::RequestContext,
    executor::{
        ExecutorName, WeakExecutorHandle,
        registry::{ExecutorRegistry, ExecutorsRegistryError},
    },
    placement::LocalOnlyPlacementStrategy,
    registry::{ActorActivationError, VirtualActorRegistry},
    utils::{CancellationHandle, CancellationToken, TasksLocalSet},
    virtual_actor::VirtualActor,
};

use super::config::RuntimeConfig;
use super::context::RuntimeContext;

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

    /// Removes the actor with the given id from the registry.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not found
    pub fn remove_if_stopped<A>(&self, id: &A::Id) -> Result<(), ActorActivationError>
    where
        A: VirtualActor,
    {
        self.actor_registry.remove_if_stopped::<A>(id)
    }

    pub async fn get_executor(
        &self,
        name: &ExecutorName,
        request_ctx: &RequestContext,
        runtime_ctx: &RuntimeContext,
    ) -> Result<WeakExecutorHandle, ExecutorsRegistryError> {
        self.executor_registry
            .get_executor(name, request_ctx, runtime_ctx)
            .await
    }

    /// Returns a locally activated actor handle for the given actor id.
    pub async fn weak_handle<A: VirtualActor>(
        &self,
        id: &A::Id,
        request_ctx: &RequestContext,
        runtime_ctx: &RuntimeContext,
    ) -> Result<WeakActorHandle<A>, ActorActivationError> {
        let reg = &self.actor_registry;
        if !reg.contains::<A>() {
            return Err(ActorActivationError::ActorNotFound(A::name()));
        }

        reg.get::<A>(id, request_ctx, runtime_ctx).await
    }

    /// Returns a locally activated actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub async fn addr<A>(
        &self,
        id: &A::Id,
        runtime_ctx: &RuntimeContext,
    ) -> Result<ActorAddress<A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        let placement = self
            .actor_registry
            .placement_strategy::<A>()?
            .unwrap_or_else(|| Arc::new(LocalOnlyPlacementStrategy::new(runtime_ctx.clone())));
        placement.activate_actor(id).await
    }

    /// Returns a locally activated actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub fn local_addr<A>(
        &self,
        id: &A::Id,
        runtime_ctx: &RuntimeContext,
    ) -> Result<LocalActorAddress<A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        let actor_registry = &self.actor_registry;
        if !actor_registry.contains::<A>() {
            return Err(ActorActivationError::ActorNotFound(A::name()));
        }
        Ok(LocalActorAddress::new(id, runtime_ctx))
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
