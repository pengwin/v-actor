use std::marker::PhantomData;

use std::time::Duration;
use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{ActorFactory, ActorId},
    context::ActorContext,
    virtual_actor::VirtualActor,
};

use super::actor::GcActor;

/// Factory for [`GcActor`]
pub struct GcActorFactory<R: AsyncRuntime, A: VirtualActor> {
    _r: PhantomData<fn(R) -> R>,
    _a: PhantomData<fn(A) -> A>,
    gc_period: Duration,
}

impl<R: AsyncRuntime, A: VirtualActor> Clone for GcActorFactory<R, A> {
    fn clone(&self) -> Self {
        Self {
            _r: self._r,
            _a: self._a,
            gc_period: self.gc_period,
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> GcActorFactory<R, A> {
    /// Creates a new [`GcActorFactory`]
    #[must_use]
    pub fn new(gc_period: Duration) -> Self {
        Self {
            _r: PhantomData,
            _a: PhantomData,
            gc_period,
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> ActorFactory<R> for GcActorFactory<R, A> {
    type Actor = GcActor<R, A>;

    async fn create(&self, (): ActorId<R, Self::Actor>, ctx: &ActorContext<R>) -> GcActor<R, A> {
        GcActor::new(ctx.runtime_context().actor_registry(), self.gc_period)
    }
}
