use std::marker::PhantomData;

use v_async_runtime::AsyncRuntime;

use crate::{context::Context, message::HandleBy, virtual_actor::VirtualActor};

use super::{Actor, ActorId, ActorParameters, actor_factory_error::ActorFactoryError};

/// Actor factory
pub trait ActorFactory<R>: Clone + Send + Sync + 'static
where
    R: AsyncRuntime,
    <<Self::Actor as Actor<R>>::VirtualActor as VirtualActor>::Envelope<R>:
        HandleBy<R, Self::Actor>,
{
    /// The actor type created by this factory
    type Actor: Actor<R>;

    /// Creates an actor instance for the given actor id
    fn create(
        &self,
        id: ActorId<R, Self::Actor>,
        ctx: &Context<R>,
    ) -> impl Future<Output = Result<Self::Actor, ActorFactoryError>>;

    /// Returns the parameters for the actor
    fn parameters(&self) -> ActorParameters {
        ActorParameters::default()
    }
}

/// Default actor factory for actors which implement [Default] trait
pub struct DefaultActorFactory<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R> + Default,
    <<LA as Actor<R>>::VirtualActor as VirtualActor>::Envelope<R>: HandleBy<R, LA>,
{
    _a: PhantomData<fn(LA) -> LA>,
    _r: PhantomData<fn(R) -> R>,
}

impl<R, LA> Default for DefaultActorFactory<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R> + Default,
    <<LA as Actor<R>>::VirtualActor as VirtualActor>::Envelope<R>: HandleBy<R, LA>,
{
    fn default() -> Self {
        Self {
            _a: PhantomData,
            _r: PhantomData,
        }
    }
}

impl<R, LA> Clone for DefaultActorFactory<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R> + Default,
    <<LA as Actor<R>>::VirtualActor as VirtualActor>::Envelope<R>: HandleBy<R, LA>,
{
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl<R, LA> ActorFactory<R> for DefaultActorFactory<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R> + Default,
    <<LA as Actor<R>>::VirtualActor as VirtualActor>::Envelope<R>: HandleBy<R, LA>,
{
    type Actor = LA;

    async fn create(
        &self,
        _: ActorId<R, Self::Actor>,
        _: &Context<R>,
    ) -> Result<LA, ActorFactoryError> {
        Ok(LA::default())
    }
}
