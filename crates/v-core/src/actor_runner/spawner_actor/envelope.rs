use std::collections::HashSet;

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::Actor,
    context::ActorContext,
    message::{
        Envelope, EnvelopeTuple, HandleBy, Message, MessageHandler, MessageProcessingError,
        Responder,
    },
    transport::TransportRegistry,
    virtual_actor::VirtualActor,
};

use super::{ActorSpawner, messages::SpawnActorMessage};

pub struct ActorSpawnerEnvelope<R>
where
    R: AsyncRuntime,
{
    message: SpawnActorMessage<R>,
    responder: Option<Responder<R, SpawnActorMessage<R>>>,
}

impl<R> Envelope<R> for ActorSpawnerEnvelope<R>
where
    R: AsyncRuntime,
{
    fn message_name(&self) -> crate::message::MessageName {
        <SpawnActorMessage<R> as Message>::name()
    }

    fn supported_messages() -> HashSet<crate::message::MessageName> {
        let mut messages = HashSet::new();
        messages.insert(<SpawnActorMessage<R> as Message>::name());
        messages
    }

    fn register_remotes<T, A>(t: T) -> T
    where
        T: TransportRegistry<R, A>,
        A: VirtualActor<Envelope<R> = Self>,
    {
        t
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, SpawnActorMessage<R>>> for ActorSpawnerEnvelope<R> {
    fn from(value: EnvelopeTuple<R, SpawnActorMessage<R>>) -> Self {
        Self {
            message: value.0,
            responder: value.1,
        }
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, SpawnActorMessage<R>>> for ActorSpawnerEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, SpawnActorMessage<R>>, Self::Error> {
        Ok((self.message, self.responder))
    }
}

impl<R> HandleBy<R, ActorSpawner<R>> for ActorSpawnerEnvelope<R>
where
    R: AsyncRuntime,
{
    async fn handle_by(
        self,
        actor: &mut ActorSpawner<R>,
        ctx: &ActorContext<R, <ActorSpawner<R> as Actor<R>>::VirtualActor>,
    ) -> Result<(), MessageProcessingError> {
        actor
            .handle_with_response(self.message, self.responder, ctx)
            .await
    }
}
