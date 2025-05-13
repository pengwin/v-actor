use std::{collections::HashSet, future};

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

use super::{IncrementMessage, TestMessage};

pub enum TestEnvelope {
    Test(EnvelopeTuple< TestMessage>),
    Increment(EnvelopeTuple< IncrementMessage>),
}

impl MessageEnvelope for TestEnvelope {
    fn message_name(&self) -> MessageName {
        match self {
            Self::Test(_) => TestMessage::name(),
            Self::Increment(_) => IncrementMessage::name(),
        }
    }

    fn request_context(&self) -> &v_core::context::RequestContext {
        match self {
            Self::Test((message, _)) => &message.request_context,
            Self::Increment((message, _)) => &message.request_context,
        }
    }

    fn supported_messages() -> HashSet<MessageName> {
        let mut res = HashSet::new();
        res.insert(TestMessage::name());
        res.insert(IncrementMessage::name());

        res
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
    ) -> impl Future<Output = Option<Result<(), ActorAddressError>>> {
        future::ready(None)
    }
}

impl< LA> HandleBy< LA> for TestEnvelope
where
    
    LA: Actor + MessageHandler< TestMessage> + MessageHandler< IncrementMessage>,
    <LA as Actor>::VirtualActor: VirtualActor<Envelope = Self>,
{
    async fn handle_by(
        self,
        actor: &mut LA,
        ctx: &ActorContext< LA::VirtualActor>,
    ) -> Result<(), MessageProcessingError> {
        match self {
            Self::Test((message, responder)) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::Increment((message, responder)) => {
                actor.handle_with_response(message, responder, ctx).await
            }
        }
    }
}

impl From<EnvelopeTuple< TestMessage>> for TestEnvelope {
    fn from(value: EnvelopeTuple< TestMessage>) -> Self {
        Self::Test((value.0, value.1))
    }
}

impl TryInto<EnvelopeTuple< TestMessage>> for TestEnvelope {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple< TestMessage>, Self::Error> {
        match self {
            Self::Test((message, result)) => Ok((message, result)),
            Self::Increment((_, _)) => Err(self),
        }
    }
}

impl From<EnvelopeTuple< IncrementMessage>> for TestEnvelope {
    fn from(value: EnvelopeTuple< IncrementMessage>) -> Self {
        Self::Increment((value.0, value.1))
    }
}

impl TryInto<EnvelopeTuple< IncrementMessage>> for TestEnvelope {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple< IncrementMessage>, Self::Error> {
        match self {
            Self::Increment((message, result)) => Ok((message, result)),
            Self::Test((_, _)) => Err(self),
        }
    }
}
