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

pub struct ActorSpawnerEnvelope
where
    
{
    message: MessageContext< SpawnActorMessage>,
    responder: Option<Responder< SpawnActorMessage>>,
}

impl MessageEnvelope for ActorSpawnerEnvelope
where
    
{
    fn message_name(&self) -> MessageName {
        <SpawnActorMessage as Message>::name()
    }

    fn supported_messages() -> HashSet<MessageName> {
        let mut messages = HashSet::new();
        messages.insert(<SpawnActorMessage as Message>::name());
        messages
    }

    fn request_context(&self) -> &RequestContext {
        &self.message.request_context
    }

    fn register_remotes<T, A>(t: T) -> T
    where
        T: TransportRegistry,
        A: VirtualActor<Envelope = Self>,
    {
        t
    }

    fn try_handle_by_remote<A: VirtualActor, T: RemoteActorAddr< A>>(
        self,
        _: &T,
    ) -> impl Future<Output = Option<Result<(), ActorAddressError>>>
    where
        Self: Sized,
    {
        future::ready(None)
    }
}

impl From<EnvelopeTuple< SpawnActorMessage>> for ActorSpawnerEnvelope {
    fn from(value: EnvelopeTuple< SpawnActorMessage>) -> Self {
        Self {
            message: value.0,
            responder: value.1,
        }
    }
}

impl TryInto<EnvelopeTuple< SpawnActorMessage>> for ActorSpawnerEnvelope {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple< SpawnActorMessage>, Self::Error> {
        Ok((self.message, self.responder))
    }
}

impl< LA> HandleBy< LA> for ActorSpawnerEnvelope
where
    
    LA: Actor + MessageHandler< SpawnActorMessage>,
    <LA as Actor>::VirtualActor: VirtualActor<Envelope = Self>,
{
    async fn handle_by(
        self,
        actor: &mut LA,
        ctx: &ActorContext< LA::VirtualActor>,
    ) -> Result<(), MessageProcessingError> {
        actor
            .handle_with_response(self.message, self.responder, ctx)
            .await
    }
}
