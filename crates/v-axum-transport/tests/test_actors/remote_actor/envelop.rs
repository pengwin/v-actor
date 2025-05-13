use std::collections::HashSet;

use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::Actor,
    context::ActorContext,
    message::{
        EnvelopeTuple, HandleBy, Message, MessageEnvelope, MessageHandler, MessageName,
        MessageProcessingError,
    },
    transport::{RemoteActorAddr, TransportRegistry},
    virtual_actor::{ActorAddressError, VirtualActor},
};

use super::{CalculateMessage, SetStateMessage};

pub enum TestEnvelope {
    Calculate(EnvelopeTuple< CalculateMessage>),
    SetState(EnvelopeTuple< SetStateMessage>),
}

impl MessageEnvelope for TestEnvelope {
    fn message_name(&self) -> MessageName {
        match self {
            Self::Calculate(_) => CalculateMessage::name(),
            Self::SetState(_) => SetStateMessage::name(),
        }
    }

    fn request_context(&self) -> &v_core::context::RequestContext {
        match self {
            Self::Calculate((msg, _)) => &msg.request_context,
            Self::SetState((msg, _)) => &msg.request_context,
        }
    }

    fn supported_messages() -> HashSet<MessageName> {
        let mut res = HashSet::new();
        res.insert(CalculateMessage::name());
        res.insert(SetStateMessage::name());

        res
    }

    fn register_remotes<T, A>(t: T) -> T
    where
        T: TransportRegistry,
        A: VirtualActor<Envelope = Self>,
    {
        t.register::<A, CalculateMessage>()
            .register::<A, SetStateMessage>()
    }

    #[allow(clippy::match_wildcard_for_single_variants)]
    async fn try_handle_by_remote<A, T>(self, remote: &T) -> Option<Result<(), ActorAddressError>>
    where
        A: VirtualActor<Envelope = Self>,
        T: RemoteActorAddr< A>,
    {
        match self {
            Self::Calculate(tuple) => Some(remote.send_tuple::<CalculateMessage>(tuple).await),
            Self::SetState(tuple) => Some(remote.send_tuple::<SetStateMessage>(tuple).await),
        }
    }
}

impl< LA> HandleBy< LA> for TestEnvelope
where
    
    LA: Actor + MessageHandler< CalculateMessage> + MessageHandler< SetStateMessage>,
    <LA as Actor>::VirtualActor: VirtualActor<Envelope = Self>,
{
    async fn handle_by(
        self,
        actor: &mut LA,
        ctx: &ActorContext< LA::VirtualActor>,
    ) -> Result<(), MessageProcessingError> {
        match self {
            Self::Calculate((message, responder)) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::SetState((message, responder)) => {
                actor.handle_with_response(message, responder, ctx).await
            }
        }
    }
}

impl From<EnvelopeTuple< CalculateMessage>> for TestEnvelope {
    fn from(value: EnvelopeTuple< CalculateMessage>) -> Self {
        Self::Calculate(value)
    }
}

impl TryInto<EnvelopeTuple< CalculateMessage>> for TestEnvelope {
    type Error = Self;

    #[allow(clippy::match_wildcard_for_single_variants)]
    fn try_into(self) -> Result<EnvelopeTuple< CalculateMessage>, Self::Error> {
        match self {
            Self::Calculate(tuple) => Ok(tuple),
            _ => Err(self),
        }
    }
}

impl From<EnvelopeTuple< SetStateMessage>> for TestEnvelope {
    fn from(value: EnvelopeTuple< SetStateMessage>) -> Self {
        Self::SetState(value)
    }
}

impl TryInto<EnvelopeTuple< SetStateMessage>> for TestEnvelope {
    type Error = Self;

    #[allow(clippy::match_wildcard_for_single_variants)]
    fn try_into(self) -> Result<EnvelopeTuple< SetStateMessage>, Self::Error> {
        match self {
            Self::SetState(tuple) => Ok(tuple),
            _ => Err(self),
        }
    }
}
