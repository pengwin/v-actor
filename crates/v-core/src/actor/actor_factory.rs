use std::{marker::PhantomData, sync::Arc};

use v_async_runtime::AsyncRuntime;

use crate::{
    context::Context, message::HandleBy, utils::BoxedSendFuture, virtual_actor::VirtualActor,
};

use super::{Actor, ActorId, ActorParameters, actor_factory_error::ActorFactoryError};

/// Actor factory
pub trait ActorFactory: Clone + Send + Sync + 'static
where
    
    <<Self::Actor as Actor>::VirtualActor as VirtualActor>::Envelope:
        HandleBy< Self::Actor>,
{
    /// The actor type created by this factory
    type Actor: Actor;

    /// Creates an actor instance for the given actor id
    fn create(
        &self,
        id: ActorId< Self::Actor>,
        ctx: &Context,
    ) -> impl Future<Output = Result<Self::Actor, ActorFactoryError>>;

    /// Returns the parameters for the actor
    fn parameters(&self) -> ActorParameters {
        ActorParameters::default()
    }
}

/// Default actor factory for actors which implement [Default] trait
pub struct DefaultActorFactory< LA>
where
    
    LA: Actor + Default,
    <<LA as Actor>::VirtualActor as VirtualActor>::Envelope: HandleBy< LA>,
{
    _a: PhantomData<fn(LA) -> LA>,
}

impl< LA> Default for DefaultActorFactory< LA>
where
    
    LA: Actor + Default,
    <<LA as Actor>::VirtualActor as VirtualActor>::Envelope: HandleBy< LA>,
{
    fn default() -> Self {
        Self {
            _a: PhantomData,
        }
    }
}

impl< LA> Clone for DefaultActorFactory< LA>
where
    
    LA: Actor + Default,
    <<LA as Actor>::VirtualActor as VirtualActor>::Envelope: HandleBy< LA>,
{
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl< LA> ActorFactory for DefaultActorFactory< LA>
where
    
    LA: Actor + Default,
    <<LA as Actor>::VirtualActor as VirtualActor>::Envelope: HandleBy< LA>,
{
    type Actor = LA;

    async fn create(
        &self,
        _: ActorId< Self::Actor>,
        _: &Context,
    ) -> Result<LA, ActorFactoryError> {
        Ok(LA::default())
    }
}

impl< LA> ActorFactory
    for Arc<
        dyn Fn(
                ActorId< LA>,
                &Context,
            ) -> BoxedSendFuture<'static, Result<LA, ActorFactoryError>>
            + Send
            + Sync,
    >
where
    
    LA: Actor,
    <<LA as Actor>::VirtualActor as VirtualActor>::Envelope: HandleBy< LA>,
{
    type Actor = LA;

    async fn create(
        &self,
        id: ActorId< Self::Actor>,
        ctx: &Context,
    ) -> Result<Self::Actor, ActorFactoryError> {
        self(id, ctx).await
    }
}

impl< LA> ActorFactory
    for Arc<dyn Fn(ActorId< LA>, &Context) -> Result<LA, ActorFactoryError> + Send + Sync>
where
    
    LA: Actor,
    <<LA as Actor>::VirtualActor as VirtualActor>::Envelope: HandleBy< LA>,
{
    type Actor = LA;

    async fn create(
        &self,
        id: ActorId< Self::Actor>,
        ctx: &Context,
    ) -> Result<Self::Actor, ActorFactoryError> {
        self(id, ctx)
    }
}

impl< LA> ActorFactory for Arc<dyn Fn(ActorId< LA>) -> LA + Send + Sync>
where
    
    LA: Actor,
    <<LA as Actor>::VirtualActor as VirtualActor>::Envelope: HandleBy< LA>,
{
    type Actor = LA;

    async fn create(
        &self,
        id: ActorId< Self::Actor>,
        _: &Context,
    ) -> Result<Self::Actor, ActorFactoryError> {
        Ok(self(id))
    }
}
