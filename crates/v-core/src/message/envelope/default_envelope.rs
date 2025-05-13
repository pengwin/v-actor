use std::collections::HashSet;

use crate::{
    actor::Actor,
    context::{ActorContext, RequestContext},
    message::{
        EnvelopeTuple, HandleBy, Message, MessageEnvelope, MessageHandler, MessageName,
        MessageProcessingError,
    },
    transport::{RemoteActorAddr, TransportRegistry},
    virtual_actor::{ActorAddressError, VirtualActor},
};
use v_async_runtime::AsyncRuntime;

/// Default envelope for actors which process `()` message.
pub struct DefaultEnvelope(pub EnvelopeTuple< ()>);

impl MessageEnvelope for DefaultEnvelope {
    fn message_name(&self) -> MessageName {
        <() as Message>::name()
    }

    fn supported_messages() -> HashSet<MessageName> {
        let mut messages = std::collections::HashSet::new();
        messages.insert(<() as Message>::name());
        messages
    }

    fn request_context(&self) -> &RequestContext {
        &self.0.0.request_context
    }

    fn register_remotes<T, A>(t: T) -> T
    where
        T: TransportRegistry,
        A: VirtualActor<Envelope = Self>,
    {
        t.register::<A, ()>()
    }

    async fn try_handle_by_remote<A, T>(self, remote: &T) -> Option<Result<(), ActorAddressError>>
    where
        A: VirtualActor<Envelope = Self>,
        T: RemoteActorAddr< A>,
    {
        Some(remote.send_tuple::<()>(self.0).await)
    }
}

impl From<EnvelopeTuple< ()>> for DefaultEnvelope {
    fn from(value: EnvelopeTuple< ()>) -> Self {
        Self(value)
    }
}

impl TryInto<EnvelopeTuple< ()>> for DefaultEnvelope {
    type Error = Self;

    #[allow(clippy::match_wildcard_for_single_variants)]
    fn try_into(self) -> Result<EnvelopeTuple< ()>, Self::Error> {
        Ok(self.0)
    }
}

impl< LA> HandleBy< LA> for DefaultEnvelope
where
    
    LA: Actor + MessageHandler< ()>,
    <LA as Actor>::VirtualActor: VirtualActor<Envelope = Self>,
{
    async fn handle_by(
        self,
        actor: &mut LA,
        ctx: &ActorContext< LA::VirtualActor>,
    ) -> Result<(), MessageProcessingError> {
        actor.handle_with_response(self.0.0, self.0.1, ctx).await
    }
}
