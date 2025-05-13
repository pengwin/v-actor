use std::{marker::PhantomData, time::Duration};

use v_core::{
    actor::{ActorFactory, ActorFactoryError},
    context::Context,
    virtual_actor::{ActorName, VirtualActor},
};

use super::actor::GcActor;

/// Factory for [`GcActor`]
pub struct GcActorFactory<A: VirtualActor> {
    _a: PhantomData<fn(A) -> A>,
    /// Idle timeout
    /// period of time the actor will wait for a message before shutting down.
    idle_timeout: Duration,
    /// Garbage collection check period
    /// period of time garbage collection actor will check state of this actor
    /// if None it won't be scheduled.
    gc_period: Duration,
}

impl< A: VirtualActor> Clone for GcActorFactory< A> {
    fn clone(&self) -> Self {
        Self {
            _a: self._a,
            idle_timeout: self.idle_timeout,
            gc_period: self.gc_period,
        }
    }
}

impl< A: VirtualActor> GcActorFactory< A> {
    pub fn new(idle_timeout: Duration, gc_period: Duration) -> Self {
        Self {
            
            _a: PhantomData,
            idle_timeout,
            gc_period,
        }
    }
}

impl< A: VirtualActor> ActorFactory for GcActorFactory< A> {
    type Actor = GcActor< A>;

    async fn create(
        &self,
        id: ActorName,
        ctx: &Context,
    ) -> Result<GcActor< A>, ActorFactoryError> {
        Ok(GcActor::new(
            id,
            self.idle_timeout,
            self.gc_period,
            ctx.parent_ctx().weak_actor_registry(),
        ))
    }
}
