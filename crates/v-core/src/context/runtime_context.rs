use std::sync::Arc;

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::ActorParameters,
    address::{ActorAddress, LocalActorAddress},
    executor::{
        ExecutorName, WeakExecutorHandle,
        registry::{ExecutorRegistry, ExecutorsRegistryError},
    },
    placement::LocalOnlyPlacementStrategy,
    registry::{ActorActivationError, VirtualActorRegistry},
    utils::CancellationToken,
    virtual_actor::VirtualActor,
};

use super::{config::RuntimeConfig, Context, RequestContext};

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
                actor_registry: actor_registry.clone(),
                executor_registry: executor_registry.clone(),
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
        self.inner.actor_registry.local_addr::<A>(id, self)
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
        let placement = self.inner.actor_registry.placement_strategy::<A>()?;
        let placement =
            placement.unwrap_or_else(|| Arc::new(LocalOnlyPlacementStrategy::new(self.clone())));
        placement.activate_actor(id).await
    }

    /// Returns reference to [`VirtualActorRegistry`]
    #[must_use]
    pub fn actor_registry(&self) -> &VirtualActorRegistry<R> {
        &self.inner.actor_registry
    }

    pub(crate) async fn get_executor(
        &self,
        name: &ExecutorName,
        request_ctx: &RequestContext<R>,
    ) -> Result<WeakExecutorHandle<R>, ExecutorsRegistryError> {
        self.inner
            .executor_registry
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
    actor_registry: VirtualActorRegistry<R>,
    /// Executor registry
    executor_registry: ExecutorRegistry<R>,
}

impl<R: AsyncRuntime> Drop for Inner<R> {
    fn drop(&mut self) {
        self.ct.cancel();
    }
}
