use std::collections::HashSet;

use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::Actor,
    context::ActorContext,
    message::{
        Envelope, FromMessage, HandleBy, Message, MessageHandler, MessageName,
        MessageProcessingError, Responder, TransportRegistry,
    },
    virtual_actor::VirtualActor,
};

use super::{
    CommunicateMessage, ExternalCounterMessage, IncrementMessage, PanicMessage, SignalMessage,
    StopMessage, TestMessage, WaitMessage,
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
}

impl<R: AsyncRuntime> Envelope<R> for TestEnvelope<R> {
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
        res
    }
    
    fn register_remotes<T: TransportRegistry<R, A>, A: VirtualActor>(t: T) -> T {
        t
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
        + MessageHandler<R, SignalMessage>,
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
        }
    }
}

impl<R: AsyncRuntime> FromMessage<R, TestMessage> for TestEnvelope<R> {
    fn from_message(message: TestMessage, result: Option<Responder<R, TestMessage>>) -> Self {
        Self::Test(message, result)
    }

    fn try_into_message(self) -> Result<(TestMessage, Option<Responder<R, TestMessage>>), Self> {
        match self {
            Self::Test(message, responder) => Ok((message, responder)),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> FromMessage<R, PanicMessage> for TestEnvelope<R> {
    fn from_message(message: PanicMessage, result: Option<Responder<R, PanicMessage>>) -> Self {
        Self::Panic(message, result)
    }

    fn try_into_message(self) -> Result<(PanicMessage, Option<Responder<R, PanicMessage>>), Self> {
        match self {
            Self::Panic(message, responder) => Ok((message, responder)),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> FromMessage<R, IncrementMessage> for TestEnvelope<R> {
    fn from_message(
        message: IncrementMessage,
        result: Option<Responder<R, IncrementMessage>>,
    ) -> Self {
        Self::Increment(message, result)
    }

    fn try_into_message(
        self,
    ) -> Result<(IncrementMessage, Option<Responder<R, IncrementMessage>>), Self> {
        match self {
            Self::Increment(message, responder) => Ok((message, responder)),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> FromMessage<R, StopMessage> for TestEnvelope<R> {
    fn from_message(message: StopMessage, result: Option<Responder<R, StopMessage>>) -> Self {
        Self::Stop(message, result)
    }

    fn try_into_message(self) -> Result<(StopMessage, Option<Responder<R, StopMessage>>), Self> {
        match self {
            Self::Stop(message, responder) => Ok((message, responder)),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> FromMessage<R, CommunicateMessage> for TestEnvelope<R> {
    fn from_message(
        message: CommunicateMessage,
        result: Option<Responder<R, CommunicateMessage>>,
    ) -> Self {
        Self::Communicate(message, result)
    }

    fn try_into_message(
        self,
    ) -> Result<(CommunicateMessage, Option<Responder<R, CommunicateMessage>>), Self> {
        match self {
            Self::Communicate(message, responder) => Ok((message, responder)),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> FromMessage<R, ExternalCounterMessage> for TestEnvelope<R> {
    fn from_message(
        message: ExternalCounterMessage,
        result: Option<Responder<R, ExternalCounterMessage>>,
    ) -> Self {
        Self::ExternalCounterMessage(message, result)
    }

    fn try_into_message(
        self,
    ) -> Result<
        (
            ExternalCounterMessage,
            Option<Responder<R, ExternalCounterMessage>>,
        ),
        Self,
    > {
        match self {
            Self::ExternalCounterMessage(message, responder) => Ok((message, responder)),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> FromMessage<R, WaitMessage> for TestEnvelope<R> {
    fn from_message(message: WaitMessage, result: Option<Responder<R, WaitMessage>>) -> Self {
        Self::PauseMessage(message, result)
    }

    fn try_into_message(self) -> Result<(WaitMessage, Option<Responder<R, WaitMessage>>), Self> {
        match self {
            Self::PauseMessage(message, responder) => Ok((message, responder)),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> FromMessage<R, SignalMessage> for TestEnvelope<R> {
    fn from_message(message: SignalMessage, result: Option<Responder<R, SignalMessage>>) -> Self {
        Self::SignalMessage(message, result)
    }

    fn try_into_message(
        self,
    ) -> Result<(SignalMessage, Option<Responder<R, SignalMessage>>), Self> {
        match self {
            Self::SignalMessage(message, responder) => Ok((message, responder)),
            _ => Err(self),
        }
    }
}
