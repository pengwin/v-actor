use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{ActorFactory, ActorFactoryError, ActorId},
    context::Context,
};

use super::RemoteActor;

#[derive(Clone, Default)]
pub struct RemoteActorFactory;

impl ActorFactory for RemoteActorFactory {
    type Actor = RemoteActor;

    async fn create(
        &self,
        id: ActorId< Self::Actor>,
        _: &Context,
    ) -> Result<Self::Actor, ActorFactoryError> {
        Ok(Self::Actor::new(id))
    }
}
