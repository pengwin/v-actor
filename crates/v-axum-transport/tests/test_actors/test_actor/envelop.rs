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

use super::{IncrementMessage, TestMessage};

pub enum TestEnvelope<R: AsyncRuntime> {
    Test(TestMessage, Option<Responder<R, TestMessage>>),
    Increment(IncrementMessage, Option<Responder<R, IncrementMessage>>),
}

impl<R: AsyncRuntime> Envelope<R> for TestEnvelope<R> {
    fn message_name(&self) -> MessageName {
        match self {
            Self::Test(_, _) => TestMessage::name(),
            Self::Increment(_, _) => IncrementMessage::name(),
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
        T: TransportRegistry<R, A>,
        A: VirtualActor<Envelope<R> = Self>,
    {
        t.register::<TestMessage>().register::<IncrementMessage>()
    }
}

impl<R, LA> HandleBy<R, LA> for TestEnvelope<R>
where
    R: AsyncRuntime,
    LA: Actor<R> + MessageHandler<R, TestMessage> + MessageHandler<R, IncrementMessage>,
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
            Self::Increment(message, responder) => {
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
            Self::Test(message, result) => Ok((message, result)),
            Self::Increment(_, _) => Err(self),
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
            Self::Increment(message, result) => Ok((message, result)),
            Self::Test(_, _) => Err(self),
        }
    }
}
