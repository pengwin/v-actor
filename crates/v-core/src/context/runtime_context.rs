use std::sync::Arc;

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::ActorParameters,
    actor_handle::WeakActorHandle,
    address::{ActorAddress, LocalActorAddress},
    executor::{
        ExecutorName, WeakExecutorHandle,
        registry::{ExecutorRegistry, ExecutorsRegistryError, WeakExecutorRegistry},
    },
    placement::LocalOnlyPlacementStrategy,
    registry::{ActorActivationError, VirtualActorRegistry, WeakVirtualActorRegistry},
    utils::CancellationToken,
    virtual_actor::VirtualActor,
};

use super::{Context, RequestContext, config::RuntimeConfig};

/// Runtime context
pub struct RuntimeContext<R: AsyncRuntime> {
    inner: Arc<Inner<R>>,
}

impl<R: AsyncRuntime> RuntimeContext<R> {
    /// Creates a new runtime context
    #[must_use]
    pub fn new(
        span: tracing::Span,
        actor_registry: &VirtualActorRegistry<R>,
        executor_registry: &ExecutorRegistry<R>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                span,
                config: RuntimeConfig::default(),
                ct: CancellationToken::default(),
                weak_actor_registry: actor_registry.downgrade(),
                executor_registry: executor_registry.downgrade(),
            }),
        }
    }

    /// Runtime wide span
    #[must_use]
    pub fn span(&self) -> &tracing::Span {
        &self.inner.span
    }

    /// Returns the runtime configuration
    #[must_use]
    pub fn config(&self) -> &RuntimeConfig {
        &self.inner.config
    }

    /// Returns the runtime cancellation token
    #[must_use]
    pub fn ct(&self) -> &CancellationToken<R> {
        &self.inner.ct
    }

    /// Returns weak reference to the actor registry
    #[must_use]
    pub fn weak_actor_registry(&self) -> &WeakVirtualActorRegistry<R> {
        &self.inner.weak_actor_registry
    }

    /// Creates a new execution context
    #[must_use]
    pub fn new_ctx(&self, parameters: &ActorParameters) -> Context<R> {
        Context::new(parameters.clone(), self)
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
        let Some(actor_registry) = self.inner.weak_actor_registry.upgrade() else {
            return Err(ActorActivationError::RegistryIsDropped);
        };
        if !actor_registry.contains::<A>() {
            return Err(ActorActivationError::ActorNotFound(A::name().to_string()));
        }
        Ok(LocalActorAddress::new(id, self))
    }

    /// Returns a locally activated actor handle for the given actor id.
    pub(crate) async fn weak_handle<A: VirtualActor>(
        &self,
        id: &A::Id,
        request_ctx: &RequestContext<R>,
    ) -> Result<WeakActorHandle<R, A>, ActorActivationError> {
        let Some(actor_registry) = self.inner.weak_actor_registry.upgrade() else {
            return Err(ActorActivationError::RegistryIsDropped);
        };
        actor_registry.get::<A>(id, request_ctx, self).await
    }

    /// Returns a locally activated actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub async fn addr<A>(&self, id: &A::Id) -> Result<ActorAddress<R, A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        let Some(actor_registry) = self.inner.weak_actor_registry.upgrade() else {
            return Err(ActorActivationError::RegistryIsDropped);
        };
        let placement = actor_registry
            .placement_strategy::<A>()?
            .unwrap_or_else(|| Arc::new(LocalOnlyPlacementStrategy::new(self.clone())));
        placement.activate_actor(id).await
    }

    pub(crate) async fn get_executor(
        &self,
        name: &ExecutorName,
        request_ctx: &RequestContext<R>,
    ) -> Result<WeakExecutorHandle<R>, ExecutorsRegistryError> {
        let Some(executor_registry) = self.inner.executor_registry.upgrade() else {
            return Err(ExecutorsRegistryError::RegistryIsDropped);
        };
        executor_registry
            .get_executor(name.clone(), request_ctx, self)
            .await
    }
}

impl<R: AsyncRuntime> Clone for RuntimeContext<R> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

struct Inner<R: AsyncRuntime> {
    /// Tracing span for the runtime
    span: tracing::Span,
    /// Runtime configuration
    config: RuntimeConfig,
    /// Runtime cancellation token
    ct: CancellationToken<R>,
    /// Actor registry
    weak_actor_registry: WeakVirtualActorRegistry<R>,
    /// Executor registry
    executor_registry: WeakExecutorRegistry<R>,
}

impl<R: AsyncRuntime> Drop for Inner<R> {
    fn drop(&mut self) {
        self.ct.cancel();
    }
}
