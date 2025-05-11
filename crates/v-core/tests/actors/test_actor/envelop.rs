use std::{collections::HashSet, future};

use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::Actor,
    context::ActorContext,
    message::{
        EnvelopeTuple, HandleBy, Message, MessageEnvelope, MessageHandler, MessageName,
        MessageProcessingError, Responder,
    },
    transport::{RemoteActorAddr, TransportRegistry},
    virtual_actor::{ActorAddressError, VirtualActor},
};

use super::{
    CommunicateMessage, ExternalCounterMessage, GetThreadNameMessage, IncrementMessage,
    PanicMessage, SignalMessage, StopMessage, TestMessage, WaitMessage,
};

pub enum TestEnvelope<R: AsyncRuntime> {
    Test(TestMessage, Option<Responder<R, TestMessage>>),
    Panic(PanicMessage, Option<Responder<R, PanicMessage>>),
    Increment(IncrementMessage, Option<Responder<R, IncrementMessage>>),
    Stop(StopMessage, Option<Responder<R, StopMessage>>),
    Communicate(CommunicateMessage, Option<Responder<R, CommunicateMessage>>),
    ExternalCounterMessage(
        ExternalCounterMessage,
        Option<Responder<R, ExternalCounterMessage>>,
    ),
    PauseMessage(WaitMessage, Option<Responder<R, WaitMessage>>),
    SignalMessage(SignalMessage, Option<Responder<R, SignalMessage>>),
    GetThreadNameMessage(
        GetThreadNameMessage,
        Option<Responder<R, GetThreadNameMessage>>,
    ),
}

impl<R: AsyncRuntime> MessageEnvelope<R> for TestEnvelope<R> {
    fn message_name(&self) -> MessageName {
        match self {
            Self::Test(_, _) => TestMessage::name(),
            Self::Panic(_, _) => PanicMessage::name(),
            Self::Increment(_, _) => IncrementMessage::name(),
            Self::Stop(_, _) => StopMessage::name(),
            Self::Communicate(_, _) => CommunicateMessage::name(),
            Self::ExternalCounterMessage(_, _) => ExternalCounterMessage::name(),
            Self::PauseMessage(_, _) => WaitMessage::name(),
            Self::SignalMessage(_, _) => SignalMessage::name(),
            Self::GetThreadNameMessage(_, _) => GetThreadNameMessage::name(),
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
            Self::Test(message, responder) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::Panic(message, responder) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::Increment(message, responder) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::Stop(message, responder) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::Communicate(message, responder) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::ExternalCounterMessage(message, responder) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::PauseMessage(message, responder) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::SignalMessage(message, responder) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::GetThreadNameMessage(message, responder) => {
                actor.handle_with_response(message, responder, ctx).await
            }
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, TestMessage>> for TestEnvelope<R> {
    fn from(t: EnvelopeTuple<R, TestMessage>) -> Self {
        Self::Test(t.0, t.1)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, TestMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, TestMessage>, Self::Error> {
        match self {
            Self::Test(message, responder) => Ok((message, responder)),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, PanicMessage>> for TestEnvelope<R> {
    fn from(t: EnvelopeTuple<R, PanicMessage>) -> Self {
        Self::Panic(t.0, t.1)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, PanicMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, PanicMessage>, Self::Error> {
        match self {
            Self::Panic(message, responder) => Ok((message, responder)),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, IncrementMessage>> for TestEnvelope<R> {
    fn from(t: EnvelopeTuple<R, IncrementMessage>) -> Self {
        Self::Increment(t.0, t.1)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, IncrementMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, IncrementMessage>, Self::Error> {
        match self {
            Self::Increment(message, responder) => Ok((message, responder)),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, StopMessage>> for TestEnvelope<R> {
    fn from(t: EnvelopeTuple<R, StopMessage>) -> Self {
        Self::Stop(t.0, t.1)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, StopMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, StopMessage>, Self::Error> {
        match self {
            Self::Stop(message, responder) => Ok((message, responder)),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, CommunicateMessage>> for TestEnvelope<R> {
    fn from(t: EnvelopeTuple<R, CommunicateMessage>) -> Self {
        Self::Communicate(t.0, t.1)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, CommunicateMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, CommunicateMessage>, Self::Error> {
        match self {
            Self::Communicate(message, responder) => Ok((message, responder)),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, ExternalCounterMessage>> for TestEnvelope<R> {
    fn from(t: EnvelopeTuple<R, ExternalCounterMessage>) -> Self {
        Self::ExternalCounterMessage(t.0, t.1)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, ExternalCounterMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, ExternalCounterMessage>, Self::Error> {
        match self {
            Self::ExternalCounterMessage(message, responder) => Ok((message, responder)),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, WaitMessage>> for TestEnvelope<R> {
    fn from(t: EnvelopeTuple<R, WaitMessage>) -> Self {
        Self::PauseMessage(t.0, t.1)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, WaitMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, WaitMessage>, Self::Error> {
        match self {
            Self::PauseMessage(message, responder) => Ok((message, responder)),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, SignalMessage>> for TestEnvelope<R> {
    fn from(t: EnvelopeTuple<R, SignalMessage>) -> Self {
        Self::SignalMessage(t.0, t.1)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, SignalMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, SignalMessage>, Self::Error> {
        match self {
            Self::SignalMessage(message, responder) => Ok((message, responder)),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, GetThreadNameMessage>> for TestEnvelope<R> {
    fn from(t: EnvelopeTuple<R, GetThreadNameMessage>) -> Self {
        Self::GetThreadNameMessage(t.0, t.1)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, GetThreadNameMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, GetThreadNameMessage>, Self::Error> {
        match self {
            Self::GetThreadNameMessage(message, responder) => Ok((message, responder)),
            _ => Err(self),
        }
    }
}
