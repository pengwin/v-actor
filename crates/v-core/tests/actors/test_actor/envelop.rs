use std::collections::HashSet;

use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::Actor,
    context::ActorContext,
    message::{
        Envelope, FromMessage, HandleBy, MessageHandler, MessageName, MessageProcessingError,
        Responder,
    },
    virtual_actor::VirtualActor,
};

use super::{PanicMessage, TestMessage};

pub enum TestEnvelope<R: AsyncRuntime> {
    TestMessage(TestMessage, Option<Responder<R, TestMessage>>),
    PanicMessage(PanicMessage, Option<Responder<R, PanicMessage>>),
}

impl<R: AsyncRuntime> Envelope<R> for TestEnvelope<R> {
    fn message_name(&self) -> MessageName {
        "TestMessage"
    }

    fn supported_messages() -> HashSet<MessageName> {
        let mut res = HashSet::new();
        res.insert("TestMessage");
        res
    }
}

impl<R, LA> HandleBy<R, LA> for TestEnvelope<R>
where
    R: AsyncRuntime,
    LA: Actor<R> + MessageHandler<R, TestMessage> + MessageHandler<R, PanicMessage>,
    <LA as Actor<R>>::VirtualActor: VirtualActor<Envelope<R> = Self>,
{
    async fn handle_by(
        self,
        actor: &mut LA,
        ctx: &ActorContext<R>,
    ) -> Result<(), MessageProcessingError> {
        match self {
            Self::TestMessage(message, responder) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::PanicMessage(message, responder) => {
                actor.handle_with_response(message, responder, ctx).await
            }
        }
    }
}

impl<R: AsyncRuntime> FromMessage<R, TestMessage> for TestEnvelope<R> {
    fn from_message(message: TestMessage, result: Option<Responder<R, TestMessage>>) -> Self {
        Self::TestMessage(message, result)
    }
}

impl<R: AsyncRuntime> FromMessage<R, PanicMessage> for TestEnvelope<R> {
    fn from_message(message: PanicMessage, result: Option<Responder<R, PanicMessage>>) -> Self {
        Self::PanicMessage(message, result)
    }
}
