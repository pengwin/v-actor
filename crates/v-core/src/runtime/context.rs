use std::{
    sync::{Arc, Weak},
    time::Duration,
};

use tracing::Span;

use crate::{
    actor::ActorParameters,
    actor_handle::WeakActorHandle,
    address::{ActorAddress, LocalActorAddress},
    context::{ActorExecutionContext, Context, RequestContext},
    executor::{ExecutorName, WeakExecutorHandle, registry::ExecutorsRegistryError},
    registry::ActorActivationError,
    utils::CancellationToken,
    virtual_actor::VirtualActor,
};

use super::inner::Inner;

/// Runtime context
pub struct RuntimeContext {
    span: tracing::Span,
    token: CancellationToken,
    inner: Weak<Inner>,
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
    pub fn new(handle: &Arc<Inner>) -> Self {
        let token = handle.ct().clone();
        let weak = Arc::downgrade(handle);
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

    /// Cancellation token for the runtime
    #[must_use]
    pub fn ct(&self) -> &CancellationToken {
        &self.token
    }

    /// Timeout for starting tasks
    #[must_use]
    pub fn task_start_timeout(&self) -> Duration {
        self.with(move |runtime| runtime.config().task_start_timeout)
            .unwrap_or(Duration::MAX) // If runtime is dropped, return max duration
    }

    /// Timeout for shutting down actors
    #[must_use]
    pub fn actor_shutdown_timeout(&self) -> Duration {
        self.with(move |runtime| runtime.config().actor_shutdown_timeout)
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
        self.inner
            .upgrade()
            .ok_or(ActorActivationError::RegistryIsDropped)?
            .local_addr::<A>(id, self)
    }

    /// Returns a locally activated actor handle for the given actor id.
    pub(crate) async fn weak_handle<A: VirtualActor>(
        &self,
        id: &A::Id,
        request_ctx: &RequestContext,
    ) -> Result<WeakActorHandle<A>, ActorActivationError> {
        self.inner
            .upgrade()
            .ok_or(ActorActivationError::RegistryIsDropped)?
            .weak_handle::<A>(id, request_ctx, self)
            .await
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
        self.inner
            .upgrade()
            .ok_or(ActorActivationError::RegistryIsDropped)?
            .addr::<A>(id, self)
            .await
    }

    pub(crate) async fn get_executor(
        &self,
        name: &ExecutorName,
        request_ctx: &RequestContext,
    ) -> Result<WeakExecutorHandle, ExecutorsRegistryError> {
        self.inner
            .upgrade()
            .ok_or(ExecutorsRegistryError::RegistryIsDropped)?
            .get_executor(name, request_ctx, self)
            .await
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
        self.inner
            .upgrade()
            .ok_or(ActorActivationError::RegistryIsDropped)?
            .remove_if_stopped::<A>(id)
    }

    /// Executes an action with the runtime handle if it's still valid.
    fn with<T, F>(&self, action: F) -> Option<T>
    where
        F: FnOnce(&Inner) -> T,
    {
        let inner = self.inner.upgrade()?;
        Some(action(inner.as_ref()))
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
