use std::{
    sync::{Arc, Weak},
    time::Duration,
};

use tracing::Span;

use crate::{
    actor::ActorParameters,
    actor_handle::WeakActorHandle,
    address::{ActorAddress, LocalActorAddress},
    context::{
        ActorExecutionContext, Context, RequestContext, runtime::handle_trait::RuntimeHandle,
    },
    executor::{
        ExecutorName, WeakExecutorHandle,
        registry::{ExecutorsRegistryError, WeakExecutorRegistry},
    },
    placement::LocalOnlyPlacementStrategy,
    registry::{ActorActivationError, WeakVirtualActorRegistry},
    utils::CancellationToken,
    virtual_actor::VirtualActor,
};

/// Runtime context
pub struct RuntimeContext {
    span: tracing::Span,
    token: CancellationToken,
    inner: Weak<dyn RuntimeHandle + Send + Sync>,
}

impl Context for RuntimeContext {
    fn is_valid(&self) -> bool {
        self.inner.upgrade().is_some()
    }

    fn cancellation_token(&self) -> &CancellationToken {
        &self.token
    }
}

impl RuntimeContext {
    /// Creates a new runtime context
    #[must_use]
    pub fn new<T: RuntimeHandle + 'static>(handle: &Arc<T>) -> Self {
        let token = handle.ct().clone();
        let weak = Arc::downgrade(handle) as Weak<dyn RuntimeHandle>;
        Self {
            span: handle.span().clone(),
            token,
            inner: weak,
        }
    }

    /// Tracing span for the runtime
    #[must_use]
    pub fn span(&self) -> &Span {
        &self.span
    }

    /// Weak reference to the actor registry
    #[must_use]
    pub fn weak_actor_registry(&self) -> WeakVirtualActorRegistry {
        self.with(|_, runtime| runtime.actor_registry().downgrade())
            .unwrap_or_default() // If runtime is dropped, return empty weak reference
    }

    /// Weak executor registry
    #[must_use]
    pub fn weak_executor_registry(&self) -> WeakExecutorRegistry {
        self.with(|_, runtime| runtime.executor_registry().downgrade())
            .unwrap_or_default() // If runtime is dropped, return empty weak reference
    }

    /// Cancellation token for the runtime
    #[must_use]
    pub fn ct(&self) -> &CancellationToken {
        &self.token
    }

    /// Timeout for starting tasks
    #[must_use]
    pub fn task_start_timeout(&self) -> Duration {
        self.with(move |_, runtime| runtime.config().task_start_timeout)
            .unwrap_or(Duration::MAX) // If runtime is dropped, return max duration
    }

    /// Timeout for shutting down actors
    #[must_use]
    pub fn actor_shutdown_timeout(&self) -> Duration {
        self.with(move |_, runtime| runtime.config().actor_shutdown_timeout)
            .unwrap_or_else(|| Duration::from_millis(0)) // If runtime is dropped, return 0 duration
    }

    /// Creates a new execution context
    #[must_use]
    pub fn new_ctx(&self, parameters: &ActorParameters) -> ActorExecutionContext {
        ActorExecutionContext::new(parameters.clone(), self)
    }

    /// Returns a locally activated actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub fn local_addr<A>(&self, id: &A::Id) -> Result<LocalActorAddress<A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        let Some(res) = self.with(move |ctx, runtime| {
            let actor_registry = runtime.actor_registry();
            if !actor_registry.contains::<A>() {
                return Err(ActorActivationError::ActorNotFound(A::name()));
            }
            Ok(LocalActorAddress::new(id, ctx))
        }) else {
            return Err(ActorActivationError::RegistryIsDropped);
        };

        res
    }

    /// Returns a locally activated actor handle for the given actor id.
    pub(crate) async fn weak_handle<A: VirtualActor>(
        &self,
        id: &A::Id,
        request_ctx: &RequestContext,
    ) -> Result<WeakActorHandle<A>, ActorActivationError> {
        let weak_reg = self.weak_actor_registry();
        let Some(reg) = weak_reg.upgrade() else {
            return Err(ActorActivationError::RegistryIsDropped);
        };
        if !reg.contains::<A>() {
            return Err(ActorActivationError::ActorNotFound(A::name()));
        }

        reg.get::<A>(id, request_ctx, self).await
    }

    /// Returns a locally activated actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub async fn addr<A>(&self, id: &A::Id) -> Result<ActorAddress<A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        let weak_actor_registry = self.weak_actor_registry();
        let Some(actor_registry) = weak_actor_registry.upgrade() else {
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
        request_ctx: &RequestContext,
    ) -> Result<WeakExecutorHandle, ExecutorsRegistryError> {
        let weak_reg = self.weak_executor_registry();
        let Some(reg) = weak_reg.upgrade() else {
            return Err(ExecutorsRegistryError::RegistryIsDropped);
        };

        reg.get_executor(name, request_ctx, self).await
    }

    /// Executes an action with the runtime handle if it's still valid.
    fn with<T, F>(&self, action: F) -> Option<T>
    where
        F: FnOnce(&Self, &dyn RuntimeHandle) -> T,
    {
        let inner = self.inner.upgrade()?;
        Some(action(self, inner.as_ref()))
    }
}

impl Clone for RuntimeContext {
    fn clone(&self) -> Self {
        Self {
            span: self.span.clone(),
            token: self.token.clone(),
            inner: self.inner.clone(),
        }
    }
}
