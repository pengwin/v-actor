use std::collections::HashSet;

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::Actor,
    context::ActorContext,
    message::{Envelope, FromMessage, HandleBy, MessageHandler, MessageProcessingError, Responder},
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
        stringify!(ActorSpawnerEnvelope)
    }

    fn supported_messages() -> HashSet<crate::message::MessageName> {
        let mut messages = HashSet::new();
        messages.insert(stringify!(ActorSpawnerEnvelope));
        messages
    }
}

impl<R: AsyncRuntime> FromMessage<R, SpawnActorMessage<R>> for ActorSpawnerEnvelope<R> {
    fn from_message(
        message: SpawnActorMessage<R>,
        result_promise: Option<Responder<R, SpawnActorMessage<R>>>,
    ) -> Self {
        Self {
            message,
            responder: result_promise,
        }
    }

    fn try_into_message(
        self,
    ) -> Result<
        (
            SpawnActorMessage<R>,
            Option<Responder<R, SpawnActorMessage<R>>>,
        ),
        Self,
    > {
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
