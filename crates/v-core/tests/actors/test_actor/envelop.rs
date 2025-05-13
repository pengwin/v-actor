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

use super::{
    CommunicateMessage, ExternalCounterMessage, GetThreadNameMessage, IncrementMessage,
    PanicMessage, SignalMessage, StopMessage, TestMessage, WaitMessage,
};

pub enum TestEnvelope {
    Test(EnvelopeTuple< TestMessage>),
    Panic(EnvelopeTuple< PanicMessage>),
    Increment(EnvelopeTuple< IncrementMessage>),
    Stop(EnvelopeTuple< StopMessage>),
    Communicate(EnvelopeTuple< CommunicateMessage>),
    ExternalCounterMessage(EnvelopeTuple< ExternalCounterMessage>),
    PauseMessage(EnvelopeTuple< WaitMessage>),
    SignalMessage(EnvelopeTuple< SignalMessage>),
    GetThreadNameMessage(EnvelopeTuple< GetThreadNameMessage>),
}

impl MessageEnvelope for TestEnvelope {
    fn message_name(&self) -> MessageName {
        match self {
            Self::Test(_) => TestMessage::name(),
            Self::Panic(_) => PanicMessage::name(),
            Self::Increment(_) => IncrementMessage::name(),
            Self::Stop(_) => StopMessage::name(),
            Self::Communicate(_) => CommunicateMessage::name(),
            Self::ExternalCounterMessage(_) => ExternalCounterMessage::name(),
            Self::PauseMessage(_) => WaitMessage::name(),
            Self::SignalMessage(_) => SignalMessage::name(),
            Self::GetThreadNameMessage(_) => GetThreadNameMessage::name(),
        }
    }

    fn request_context(&self) -> &v_core::context::RequestContext {
        match self {
            Self::Test((msg, _)) => &msg.request_context,
            Self::Panic((msg, _)) => &msg.request_context,
            Self::Increment((msg, _)) => &msg.request_context,
            Self::Stop((msg, _)) => &msg.request_context,
            Self::Communicate((msg, _)) => &msg.request_context,
            Self::ExternalCounterMessage((msg, _)) => &msg.request_context,
            Self::PauseMessage((msg, _)) => &msg.request_context,
            Self::SignalMessage((msg, _)) => &msg.request_context,
            Self::GetThreadNameMessage((msg, _)) => &msg.request_context,
        }
    }

    fn supported_messages() -> HashSet<MessageName> {
        let mut res = HashSet::new();
        res.insert(TestMessage::name());
        res.insert(IncrementMessage::name());
        res.insert(PanicMessage::name());
        res.insert(StopMessage::name());
        res.insert(CommunicateMessage::name());
        res.insert(ExternalCounterMessage::name());
        res.insert(WaitMessage::name());
        res.insert(SignalMessage::name());
        res.insert(GetThreadNameMessage::name());
        res
    }

    fn register_remotes<T: TransportRegistry, A: VirtualActor>(t: T) -> T {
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
    
    LA: Actor
        + MessageHandler< TestMessage>
        + MessageHandler< PanicMessage>
        + MessageHandler< IncrementMessage>
        + MessageHandler< StopMessage>
        + MessageHandler< CommunicateMessage>
        + MessageHandler< ExternalCounterMessage>
        + MessageHandler< WaitMessage>
        + MessageHandler< SignalMessage>
        + MessageHandler< GetThreadNameMessage>,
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
            Self::Panic((message, responder)) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::Increment((message, responder)) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::Stop((message, responder)) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::Communicate((message, responder)) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::ExternalCounterMessage((message, responder)) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::PauseMessage((message, responder)) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::SignalMessage((message, responder)) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::GetThreadNameMessage((message, responder)) => {
                actor.handle_with_response(message, responder, ctx).await
            }
        }
    }
}

impl From<EnvelopeTuple< TestMessage>> for TestEnvelope {
    fn from(t: EnvelopeTuple< TestMessage>) -> Self {
        Self::Test(t)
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

impl From<EnvelopeTuple< PanicMessage>> for TestEnvelope {
    fn from(t: EnvelopeTuple< PanicMessage>) -> Self {
        Self::Panic(t)
    }
}

impl TryInto<EnvelopeTuple< PanicMessage>> for TestEnvelope {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple< PanicMessage>, Self::Error> {
        match self {
            Self::Panic(t) => Ok(t),
            _ => Err(self),
        }
    }
}

impl From<EnvelopeTuple< IncrementMessage>> for TestEnvelope {
    fn from(t: EnvelopeTuple< IncrementMessage>) -> Self {
        Self::Increment(t)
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

impl From<EnvelopeTuple< StopMessage>> for TestEnvelope {
    fn from(t: EnvelopeTuple< StopMessage>) -> Self {
        Self::Stop(t)
    }
}

impl TryInto<EnvelopeTuple< StopMessage>> for TestEnvelope {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple< StopMessage>, Self::Error> {
        match self {
            Self::Stop(t) => Ok(t),
            _ => Err(self),
        }
    }
}

impl From<EnvelopeTuple< CommunicateMessage>> for TestEnvelope {
    fn from(t: EnvelopeTuple< CommunicateMessage>) -> Self {
        Self::Communicate(t)
    }
}

impl TryInto<EnvelopeTuple< CommunicateMessage>> for TestEnvelope {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple< CommunicateMessage>, Self::Error> {
        match self {
            Self::Communicate(t) => Ok(t),
            _ => Err(self),
        }
    }
}

impl From<EnvelopeTuple< ExternalCounterMessage>> for TestEnvelope {
    fn from(t: EnvelopeTuple< ExternalCounterMessage>) -> Self {
        Self::ExternalCounterMessage(t)
    }
}

impl TryInto<EnvelopeTuple< ExternalCounterMessage>> for TestEnvelope {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple< ExternalCounterMessage>, Self::Error> {
        match self {
            Self::ExternalCounterMessage(t) => Ok(t),
            _ => Err(self),
        }
    }
}

impl From<EnvelopeTuple< WaitMessage>> for TestEnvelope {
    fn from(t: EnvelopeTuple< WaitMessage>) -> Self {
        Self::PauseMessage(t)
    }
}

impl TryInto<EnvelopeTuple< WaitMessage>> for TestEnvelope {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple< WaitMessage>, Self::Error> {
        match self {
            Self::PauseMessage(t) => Ok(t),
            _ => Err(self),
        }
    }
}

impl From<EnvelopeTuple< SignalMessage>> for TestEnvelope {
    fn from(t: EnvelopeTuple< SignalMessage>) -> Self {
        Self::SignalMessage(t)
    }
}

impl TryInto<EnvelopeTuple< SignalMessage>> for TestEnvelope {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple< SignalMessage>, Self::Error> {
        match self {
            Self::SignalMessage(t) => Ok(t),
            _ => Err(self),
        }
    }
}

impl From<EnvelopeTuple< GetThreadNameMessage>> for TestEnvelope {
    fn from(t: EnvelopeTuple< GetThreadNameMessage>) -> Self {
        Self::GetThreadNameMessage(t)
    }
}

impl TryInto<EnvelopeTuple< GetThreadNameMessage>> for TestEnvelope {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple< GetThreadNameMessage>, Self::Error> {
        match self {
            Self::GetThreadNameMessage(t) => Ok(t),
            _ => Err(self),
        }
    }
}
