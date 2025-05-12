use std::{collections::HashSet, future};

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::Actor,
    context::{ActorContext, MessageContext, RequestContext},
    message::{
        EnvelopeTuple, HandleBy, Message, MessageEnvelope, MessageHandler, MessageName,
        MessageProcessingError, Responder,
    },
    transport::{RemoteActorAddr, TransportRegistry},
    virtual_actor::{ActorAddressError, VirtualActor},
};

use super::messages::SpawnActorMessage;

pub struct ActorSpawnerEnvelope<R>
where
    R: AsyncRuntime,
{
    message: MessageContext<R, SpawnActorMessage<R>>,
    responder: Option<Responder<R, SpawnActorMessage<R>>>,
}

impl<R> MessageEnvelope<R> for ActorSpawnerEnvelope<R>
where
    R: AsyncRuntime,
{
    fn message_name(&self) -> MessageName {
        <SpawnActorMessage<R> as Message>::name()
    }

    fn supported_messages() -> HashSet<MessageName> {
        let mut messages = HashSet::new();
        messages.insert(<SpawnActorMessage<R> as Message>::name());
        messages
    }

    fn request_context(&self) -> &RequestContext<R> {
        &self.message.request_context
    }

    fn register_remotes<T, A>(t: T) -> T
    where
        T: TransportRegistry<R>,
        A: VirtualActor<Envelope<R> = Self>,
    {
        t
    }

    fn try_handle_by_remote<A: VirtualActor, T: RemoteActorAddr<R, A>>(
        self,
        _: &T,
    ) -> impl Future<Output = Option<Result<(), ActorAddressError>>>
    where
        Self: Sized,
    {
        future::ready(None)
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

impl<R, LA> HandleBy<R, LA> for ActorSpawnerEnvelope<R>
where
    R: AsyncRuntime,
    LA: Actor<R> + MessageHandler<R, SpawnActorMessage<R>>,
    <LA as Actor<R>>::VirtualActor: VirtualActor<Envelope<R> = Self>,
{
    async fn handle_by(
        self,
        actor: &mut LA,
        ctx: &ActorContext<R, LA::VirtualActor>,
    ) -> Result<(), MessageProcessingError> {
        actor
            .handle_with_response(self.message, self.responder, ctx)
            .await
    }
}
