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

use super::{IncrementMessage, SendRemoteMessage, TestMessage};

pub enum TestEnvelope {
    Test(EnvelopeTuple< TestMessage>),
    Increment(EnvelopeTuple< IncrementMessage>),
    SendRemote(EnvelopeTuple< SendRemoteMessage>),
}

impl MessageEnvelope for TestEnvelope {
    fn message_name(&self) -> MessageName {
        match self {
            Self::Test(_) => TestMessage::name(),
            Self::Increment(_) => IncrementMessage::name(),
            Self::SendRemote(_) => SendRemoteMessage::name(),
        }
    }

    fn request_context(&self) -> &v_core::context::RequestContext {
        match self {
            Self::Test((msg, _)) => &msg.request_context,
            Self::Increment((msg, _)) => &msg.request_context,
            Self::SendRemote((msg, _)) => &msg.request_context,
        }
    }

    fn supported_messages() -> HashSet<MessageName> {
        let mut res = HashSet::new();
        res.insert(TestMessage::name());
        res.insert(IncrementMessage::name());
        res.insert(SendRemoteMessage::name());

        res
    }

    fn register_remotes<T, A>(t: T) -> T
    where
        T: TransportRegistry,
        A: VirtualActor<Envelope = Self>,
    {
        t.register::<A, TestMessage>()
            .register::<A, IncrementMessage>()
            .register::<A, SendRemoteMessage>()
    }

    #[allow(clippy::match_wildcard_for_single_variants)]
    async fn try_handle_by_remote<A, T>(self, remote: &T) -> Option<Result<(), ActorAddressError>>
    where
        A: VirtualActor<Envelope = Self>,
        T: RemoteActorAddr< A>,
    {
        match self {
            Self::Test(t) => Some(remote.send_tuple::<TestMessage>(t).await),
            Self::SendRemote(t) => Some(remote.send_tuple::<SendRemoteMessage>(t).await),
            _ => None,
        }
    }
}

impl< LA> HandleBy< LA> for TestEnvelope
where
    
    LA: Actor
        + MessageHandler< TestMessage>
        + MessageHandler< IncrementMessage>
        + MessageHandler< SendRemoteMessage>,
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
            Self::SendRemote((message, responder)) => {
                actor.handle_with_response(message, responder, ctx).await
            }
        }
    }
}

impl From<EnvelopeTuple< TestMessage>> for TestEnvelope {
    fn from(value: EnvelopeTuple< TestMessage>) -> Self {
        Self::Test(value)
    }
}

impl TryInto<EnvelopeTuple< TestMessage>> for TestEnvelope {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple< TestMessage>, Self::Error> {
        match self {
            Self::Test(t) => Ok(t),
            _ => Err(self),
        }
    }
}

impl From<EnvelopeTuple< IncrementMessage>> for TestEnvelope {
    fn from(value: EnvelopeTuple< IncrementMessage>) -> Self {
        Self::Increment(value)
    }
}

impl TryInto<EnvelopeTuple< IncrementMessage>> for TestEnvelope {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple< IncrementMessage>, Self::Error> {
        match self {
            Self::Increment(t) => Ok(t),
            _ => Err(self),
        }
    }
}

impl From<EnvelopeTuple< SendRemoteMessage>> for TestEnvelope {
    fn from(value: EnvelopeTuple< SendRemoteMessage>) -> Self {
        Self::SendRemote(value)
    }
}

impl TryInto<EnvelopeTuple< SendRemoteMessage>> for TestEnvelope {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple< SendRemoteMessage>, Self::Error> {
        match self {
            Self::SendRemote(t) => Ok(t),
            _ => Err(self),
        }
    }
}
