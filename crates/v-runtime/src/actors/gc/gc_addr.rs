use std::{collections::HashMap, marker::PhantomData};

use v_async_runtime::AsyncRuntime;
use v_core::{
    context::WeakActorContext,
    local_address::LocalActorAddress,
    registry::VirtualActorRegistry,
    virtual_actor::{ActorAddressError, VirtualActor},
};

use super::{
    ActorStatsView,
    messages::{AddActorMessage, GcActorsMessage, GetStatsMessage},
    virtual_actor::GcVirtualActor,
};

/// Address for Garbage collector actor
pub struct GcAddr<R: AsyncRuntime, A: VirtualActor> {
    _a: PhantomData<fn(A) -> A>,
    inner: LocalActorAddress<R, GcVirtualActor>,
}

impl<R: AsyncRuntime, A: VirtualActor> GcAddr<R, A> {
    /// Creates a new address for the garbage collector actor
    #[must_use]
    pub fn new(inner: LocalActorAddress<R, GcVirtualActor>) -> Self {
        Self {
            _a: PhantomData,
            inner,
        }
    }

    /// Adds an actor to the garbage collector
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub async fn add_actor(
        &self,
        id: &A::Id,
        weak_ctx: &WeakActorContext<R>,
        actor_registry: &VirtualActorRegistry<R>,
    ) -> Result<(), ActorAddressError> {
        self.inner
            .dispatch_local(AddActorMessage::<R, A> {
                id: id.clone(),
                weak_ctx: weak_ctx.clone(),
                actor_registry: actor_registry.clone(),
                start_gc: true,
            })
            .await
    }

    /// Gets the stats of the garbage collector
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub async fn get_stats(&self) -> Result<HashMap<A::Id, ActorStatsView>, ActorAddressError> {
        self.inner
            .send_local(GetStatsMessage::<R, A>::default())
            .await
    }

    /// Schedules garbage collection
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub async fn gc_actors(&self) -> Result<(), ActorAddressError> {
        self.inner
            .dispatch_local(GcActorsMessage { start_gc: true })
            .await
    }
}
