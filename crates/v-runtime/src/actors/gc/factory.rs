use std::marker::PhantomData;

use v_async_runtime::AsyncRuntime;
use v_core::{actor::ActorFactory, context::ActorContext};

use super::actor::GcActor;

/// Factory for [`GcActor`]
pub struct GcActorFactory<R: AsyncRuntime> {
    _r: PhantomData<fn(R) -> R>,
}

impl<R: AsyncRuntime> Clone for GcActorFactory<R> {
    fn clone(&self) -> Self {
        Self { _r: self._r }
    }
}

impl<R: AsyncRuntime> Default for GcActorFactory<R> {
    fn default() -> Self {
        Self { _r: PhantomData }
    }
}

impl<R: AsyncRuntime> ActorFactory<R> for GcActorFactory<R> {
    type Actor = GcActor<R>;

    async fn create(&self, id: String, _: &ActorContext<R>) -> GcActor<R> {
        GcActor::new(id)
    }
}
