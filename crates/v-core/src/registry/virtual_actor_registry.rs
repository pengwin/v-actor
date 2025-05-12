use std::{
    collections::HashMap,
    marker::PhantomData,
    sync::{Arc, Weak},
    time::Duration,
};

use v_async_runtime::AsyncRuntime;

use crate::{
    actor_handle::WeakActorHandle,
    context::{RequestContext, RuntimeContext},
    placement::ActorPlacementStrategy,
    utils::TasksLocalSet,
    virtual_actor::{ActorName, VirtualActor},
};

use super::{ActorActivationError, actor_activator::ActorActivator, any_activator::AnyActivator};

/// A registry for [`VirtualActor`]s.
pub struct VirtualActorRegistry<R>
where
    R: AsyncRuntime,
{
    inner: Arc<Inner<R>>,
}

/// A weak reference to the [`VirtualActorRegistry`].
pub struct WeakVirtualActorRegistry<R>
where
    R: AsyncRuntime,
{
    inner: Weak<Inner<R>>,
}

impl<R> WeakVirtualActorRegistry<R>
where
    R: AsyncRuntime,
{
    /// Upgrades the [`WeakVirtualActorRegistry`] to a [`VirtualActorRegistry`] if the inner value
    /// has not been dropped.
    #[must_use]
    pub fn upgrade(&self) -> Option<VirtualActorRegistry<R>> {
        self.inner
            .upgrade()
            .map(|inner| VirtualActorRegistry { inner })
    }
}

impl<R> Clone for WeakVirtualActorRegistry<R>
where
    R: AsyncRuntime,
{
    fn clone(&self) -> Self {
        Self {
            inner: Weak::clone(&self.inner),
        }
    }
}

impl<R> VirtualActorRegistry<R>
where
    R: AsyncRuntime,
{
    /// Creates a new [`VirtualActorRegistry`].
    #[must_use]
    pub fn new(actors: HashMap<ActorName, AnyActivator<R>>) -> Self {
        Self {
            inner: Arc::new(Inner::new(actors)),
        }
    }

    /// Downgrades the [`VirtualActorRegistry`] to a [`WeakVirtualActorRegistry`].
    #[must_use]
    pub fn downgrade(&self) -> WeakVirtualActorRegistry<R> {
        WeakVirtualActorRegistry {
            inner: Arc::downgrade(&self.inner),
        }
    }

    /// Returns [`ActorPlacementStrategy`] for specified actor
    ///
    /// # Errors
    ///
    /// Returns error if actor is known
    pub fn placement_strategy<A: VirtualActor>(
        &self,
    ) -> Result<Option<Arc<dyn ActorPlacementStrategy<R, A>>>, ActorActivationError> {
        let activator = self.inner.activator::<A>()?;
        Ok(activator.placement_strategy())
    }

    /// Checks if the registry contains a type of [`VirtualActor`].
    #[must_use]
    pub fn contains<A>(&self) -> bool
    where
        A: VirtualActor,
    {
        self.inner.contains::<A>()
    }

    pub(crate) async fn get<A>(
        &self,
        id: &A::Id,
        request_ctx: &RequestContext<R>,
        runtime_ctx: &RuntimeContext<R>,
    ) -> Result<WeakActorHandle<R, A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        let _guard = runtime_ctx.span().enter();
        self.inner.get::<A>(id, request_ctx, runtime_ctx).await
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
        self.inner.remove_if_stopped::<A>(id)
    }

    /// Gracefully shuts down all actors in the registry.
    pub fn graceful_shutdown(&self, waiters: &mut TasksLocalSet<R>) {
        self.inner.graceful_shutdown(waiters);
    }

    /// Waits for all actors in the registry to shut down.
    pub fn wait_shutdown(&self, waiters: &mut TasksLocalSet<R>, timeout: Duration) {
        self.inner.wait_shutdown(waiters, timeout);
    }
}

struct Inner<R>
where
    R: AsyncRuntime,
{
    _r: PhantomData<fn(R) -> R>,
    actors: HashMap<ActorName, AnyActivator<R>>,
}

impl<R> Inner<R>
where
    R: AsyncRuntime,
{
    fn new(actors: HashMap<ActorName, AnyActivator<R>>) -> Self {
        Self {
            _r: PhantomData,
            actors,
        }
    }

    pub async fn get<A>(
        &self,
        id: &A::Id,
        request_ctx: &RequestContext<R>,
        runtime_ctx: &RuntimeContext<R>,
    ) -> Result<WeakActorHandle<R, A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        let activator = self.activator::<A>()?;
        activator.get(id, request_ctx, runtime_ctx).await
    }

    pub fn contains<A>(&self) -> bool
    where
        A: VirtualActor,
    {
        let actor_name = A::name();
        self.actors.contains_key(&actor_name)
    }

    pub fn remove_if_stopped<A>(&self, id: &A::Id) -> Result<(), ActorActivationError>
    where
        A: VirtualActor,
    {
        let activator = self.activator::<A>()?;
        activator.remove_if_stopped(id);

        Ok(())
    }

    pub fn graceful_shutdown(&self, waiters: &mut TasksLocalSet<R>) {
        for activator in self.actors.values() {
            activator.shutdown_gracefully(waiters);
        }
    }

    fn wait_shutdown(&self, waiters: &mut TasksLocalSet<R>, timeout: Duration) {
        for activator in self.actors.values() {
            activator.wait_shutdown(waiters, timeout);
        }
    }

    fn activator<A>(&self) -> Result<&ActorActivator<R, A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        let actor_name = A::name();
        let any = self
            .actors
            .get(&actor_name)
            .ok_or_else(|| ActorActivationError::ActorNotFound(actor_name.to_string()))?;
        let activator =
            any.downcast::<A>()
                .ok_or_else(|| ActorActivationError::ActivatorCastError {
                    activator_type: any.actor_name.clone(),
                    target_type: A::name(),
                })?;

        Ok(activator)
    }
}
