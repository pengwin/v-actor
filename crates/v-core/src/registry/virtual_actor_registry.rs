use std::{collections::HashMap, marker::PhantomData, sync::Arc};

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::ActorAddress,
    virtual_actor::{ActorName, VirtualActor, WeakActorHandle},
};

use super::{ActorActivationError, any_activator::AnyActivator};

/// A registry for [`VirtualActor`]s.
pub struct VirtualActorRegistry<R>
where
    R: AsyncRuntime,
{
    inner: Arc<Inner<R>>,
}

impl<R> Clone for VirtualActorRegistry<R>
where
    R: AsyncRuntime,
{
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<R> VirtualActorRegistry<R>
where
    R: AsyncRuntime,
{
    /// Creates a new [`VirtualActorRegistry`].
    #[must_use]
    pub fn new(actors: HashMap<ActorName, AnyActivator>) -> Self {
        Self {
            inner: Arc::new(Inner::new(actors)),
        }
    }

    /// Returns an actor address for the given actor id.
    /// 
    /// # Errors
    /// 
    /// Returns an error if the actor was not activated
    pub async fn addr<A>(&self, id: A::Id) -> Result<ActorAddress<R, A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        let weak_handle = self.get::<A>(id.clone()).await?;
        Ok(ActorAddress::new(self, id, weak_handle))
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
        id: A::Id,
    ) -> Result<WeakActorHandle<R, A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        self.inner.get::<A>(id).await
    }
}

struct Inner<R>
where
    R: AsyncRuntime,
{
    _r: PhantomData<fn(R) -> R>,
    actors: HashMap<ActorName, AnyActivator>,
}

impl<R> Inner<R>
where
    R: AsyncRuntime,
{
    fn new(actors: HashMap<ActorName, AnyActivator>) -> Self {
        Self {
            _r: PhantomData,
            actors,
        }
    }

    pub async fn get<A>(&self, id: A::Id) -> Result<WeakActorHandle<R, A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        let actor_name = A::name();
        let any = self
            .actors
            .get(&actor_name)
            .ok_or_else(|| ActorActivationError::ActorNotFound(actor_name.to_string()))?;
        let activator =
            any.downcast::<R, A>()
                .ok_or_else(|| ActorActivationError::ActivatorCastError {
                    activator_type: any.actor_name.to_owned(),
                    target_type: A::name().to_owned(),
                })?;
        activator.get(id).await
    }

    pub fn contains<A>(&self) -> bool
    where
        A: VirtualActor,
    {
        let actor_name = A::name();
        self.actors.contains_key(&actor_name)
    }
}
