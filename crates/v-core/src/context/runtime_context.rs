use std::sync::Arc;

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{Actor, ActorParameters},
    executor::{
        ExecutorName, WeakExecutorHandle,
        registry::{ExecutorRegistry, ExecutorsRegistryError},
    },
    local_address::LocalActorAddress,
    registry::{ActorActivationError, VirtualActorRegistry},
    utils::CancellationToken,
    virtual_actor::VirtualActor,
};

use super::{ActorContext, config::RuntimeConfig};

/// Runtime context
pub struct RuntimeContext<R: AsyncRuntime> {
    inner: Arc<Inner<R>>,
}

impl<R: AsyncRuntime> RuntimeContext<R> {
    /// Creates a new runtime context
    #[must_use]
    pub fn new(
        actor_registry: &VirtualActorRegistry<R>,
        executor_registry: &ExecutorRegistry<R>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                config: RuntimeConfig::default(),
                ct: CancellationToken::default(),
                actor_registry: actor_registry.clone(),
                executor_registry: executor_registry.clone(),
            }),
        }
    }

    /// Returns the runtime configuration
    #[allow(clippy::missing_const_for_fn)]
    #[must_use]
    pub fn config(&self) -> &RuntimeConfig {
        &self.inner.config
    }

    /// Returns the runtime cancellation token
    #[allow(clippy::missing_const_for_fn)]
    #[must_use]
    pub fn ct(&self) -> &CancellationToken<R> {
        &self.inner.ct
    }

    /// Creates a new actor context
    #[must_use]
    pub fn new_actor_ctx<A: Actor<R>>(&self, parameters: &ActorParameters) -> ActorContext<R> {
        ActorContext::new(A::name(), parameters.clone(), self)
    }

    /// Returns an actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub fn addr<A>(&self, id: A::Id) -> Result<LocalActorAddress<R, A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        self.inner.actor_registry.addr::<A>(id, self)
    }

    /// Returns reference to [`VirtualActorRegistry`]
    #[must_use]
    #[allow(clippy::missing_const_for_fn)]
    pub fn actor_registry(&self) -> &VirtualActorRegistry<R> {
        &self.inner.actor_registry
    }

    pub(crate) async fn get_executor(
        &self,
        name: ExecutorName,
    ) -> Result<WeakExecutorHandle<R>, ExecutorsRegistryError> {
        self.inner.executor_registry.get_executor(name, self).await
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
