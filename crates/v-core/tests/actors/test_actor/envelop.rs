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

pub enum TestEnvelope<R: AsyncRuntime> {
    Test(EnvelopeTuple<R, TestMessage>),
    Panic(EnvelopeTuple<R, PanicMessage>),
    Increment(EnvelopeTuple<R, IncrementMessage>),
    Stop(EnvelopeTuple<R, StopMessage>),
    Communicate(EnvelopeTuple<R, CommunicateMessage>),
    ExternalCounterMessage(EnvelopeTuple<R, ExternalCounterMessage>),
    PauseMessage(EnvelopeTuple<R, WaitMessage>),
    SignalMessage(EnvelopeTuple<R, SignalMessage>),
    GetThreadNameMessage(EnvelopeTuple<R, GetThreadNameMessage>),
}

impl<R: AsyncRuntime> MessageEnvelope<R> for TestEnvelope<R> {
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

    fn request_context(&self) -> &v_core::context::RequestContext<R> {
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

    fn register_remotes<T: TransportRegistry<R>, A: VirtualActor>(t: T) -> T {
        t
    }

    fn try_handle_by_remote<A: VirtualActor, T: RemoteActorAddr<R, A>>(
        self,
        _: &T,
    ) -> impl Future<Output = Option<Result<(), ActorAddressError>>> {
        future::ready(None)
    }
}

impl<R, LA> HandleBy<R, LA> for TestEnvelope<R>
where
    R: AsyncRuntime,
    LA: Actor<R>
        + MessageHandler<R, TestMessage>
        + MessageHandler<R, PanicMessage>
        + MessageHandler<R, IncrementMessage>
        + MessageHandler<R, StopMessage>
        + MessageHandler<R, CommunicateMessage>
        + MessageHandler<R, ExternalCounterMessage>
        + MessageHandler<R, WaitMessage>
        + MessageHandler<R, SignalMessage>
        + MessageHandler<R, GetThreadNameMessage>,
    <LA as Actor<R>>::VirtualActor: VirtualActor<Envelope<R> = Self>,
{
    async fn handle_by(
        self,
        actor: &mut LA,
        ctx: &ActorContext<R, LA::VirtualActor>,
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

impl<R: AsyncRuntime> From<EnvelopeTuple<R, TestMessage>> for TestEnvelope<R> {
    fn from(t: EnvelopeTuple<R, TestMessage>) -> Self {
        Self::Test(t)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, TestMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, TestMessage>, Self::Error> {
        match self {
            Self::Test(t) => Ok(t),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, PanicMessage>> for TestEnvelope<R> {
    fn from(t: EnvelopeTuple<R, PanicMessage>) -> Self {
        Self::Panic(t)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, PanicMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, PanicMessage>, Self::Error> {
        match self {
            Self::Panic(t) => Ok(t),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, IncrementMessage>> for TestEnvelope<R> {
    fn from(t: EnvelopeTuple<R, IncrementMessage>) -> Self {
        Self::Increment(t)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, IncrementMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, IncrementMessage>, Self::Error> {
        match self {
            Self::Increment(t) => Ok(t),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, StopMessage>> for TestEnvelope<R> {
    fn from(t: EnvelopeTuple<R, StopMessage>) -> Self {
        Self::Stop(t)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, StopMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, StopMessage>, Self::Error> {
        match self {
            Self::Stop(t) => Ok(t),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, CommunicateMessage>> for TestEnvelope<R> {
    fn from(t: EnvelopeTuple<R, CommunicateMessage>) -> Self {
        Self::Communicate(t)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, CommunicateMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, CommunicateMessage>, Self::Error> {
        match self {
            Self::Communicate(t) => Ok(t),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, ExternalCounterMessage>> for TestEnvelope<R> {
    fn from(t: EnvelopeTuple<R, ExternalCounterMessage>) -> Self {
        Self::ExternalCounterMessage(t)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, ExternalCounterMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, ExternalCounterMessage>, Self::Error> {
        match self {
            Self::ExternalCounterMessage(t) => Ok(t),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, WaitMessage>> for TestEnvelope<R> {
    fn from(t: EnvelopeTuple<R, WaitMessage>) -> Self {
        Self::PauseMessage(t)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, WaitMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, WaitMessage>, Self::Error> {
        match self {
            Self::PauseMessage(t) => Ok(t),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, SignalMessage>> for TestEnvelope<R> {
    fn from(t: EnvelopeTuple<R, SignalMessage>) -> Self {
        Self::SignalMessage(t)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, SignalMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, SignalMessage>, Self::Error> {
        match self {
            Self::SignalMessage(t) => Ok(t),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, GetThreadNameMessage>> for TestEnvelope<R> {
    fn from(t: EnvelopeTuple<R, GetThreadNameMessage>) -> Self {
        Self::GetThreadNameMessage(t)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, GetThreadNameMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, GetThreadNameMessage>, Self::Error> {
        match self {
            Self::GetThreadNameMessage(t) => Ok(t),
            _ => Err(self),
        }
    }
}
