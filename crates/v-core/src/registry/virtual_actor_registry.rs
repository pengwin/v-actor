use std::{collections::HashMap, sync::Arc, time::Duration};

use crate::{
    actor_handle::WeakActorHandle,
    context::RequestContext,
    placement::ActorPlacementStrategy,
    runtime::RuntimeContext,
    utils::TasksLocalSet,
    virtual_actor::{ActorName, VirtualActor},
};

use super::{ActorActivationError, actor_activator::ActorActivator, any_activator::AnyActivator};

/// A registry for [`VirtualActor`]s.
pub struct VirtualActorRegistry {
    actors: HashMap<ActorName, AnyActivator>,
}

impl VirtualActorRegistry {
    /// Creates a new [`VirtualActorRegistry`].
    #[must_use]
    pub fn new(actors: HashMap<ActorName, AnyActivator>) -> Self {
        Self { actors }
    }

    /// Returns [`ActorPlacementStrategy`] for specified actor
    ///
    /// # Errors
    ///
    /// Returns error if actor is known
    pub fn placement_strategy<A: VirtualActor>(
        &self,
    ) -> Result<Option<Arc<dyn ActorPlacementStrategy<A>>>, ActorActivationError> {
        let activator = self.activator::<A>()?;
        Ok(activator.placement_strategy())
    }

    pub(crate) async fn get<A>(
        &self,
        id: &A::Id,
        request_ctx: &RequestContext,
        runtime_ctx: &RuntimeContext,
    ) -> Result<WeakActorHandle<A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        let activator = self.activator::<A>()?;
        activator.get(id, request_ctx, runtime_ctx).await
    }

    /// Checks if the registry contains a type of [`VirtualActor`].
    #[must_use]
    pub fn contains<A>(&self) -> bool
    where
        A: VirtualActor,
    {
        let actor_name = A::name();
        self.actors.contains_key(&actor_name)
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
        let activator = self.activator::<A>()?;
        activator.remove_if_stopped(id);

        Ok(())
    }

    /// Gracefully shuts down all actors in the registry.
    pub fn graceful_shutdown(&self, waiters: &mut TasksLocalSet) {
        for activator in self.actors.values() {
            activator.shutdown_gracefully(waiters);
        }
    }

    /// Waits for all actors in the registry to shut down.
    pub fn wait_shutdown(&self, waiters: &mut TasksLocalSet, timeout: Duration) {
        for activator in self.actors.values() {
            activator.wait_shutdown(waiters, timeout);
        }
    }

    fn activator<A>(&self) -> Result<&ActorActivator<A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        let actor_name = A::name();
        let any = self
            .actors
            .get(&actor_name)
            .ok_or_else(|| ActorActivationError::ActorNotFound(actor_name))?;
        let activator =
            any.downcast::<A>()
                .ok_or_else(|| ActorActivationError::ActivatorCastError {
                    activator_type: any.actor_name.clone(),
                    target_type: A::name(),
                })?;

        Ok(activator)
    }
}
