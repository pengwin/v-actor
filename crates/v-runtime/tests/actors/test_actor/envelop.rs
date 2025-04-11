use std::collections::HashSet;

use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::Actor,
    context::ActorContext,
    message::{
        Envelope, FromMessage, HandleBy, Message, MessageHandler, MessageName,
        MessageProcessingError, Responder,
    },
    virtual_actor::VirtualActor,
};

use super::TestMessage;

pub enum TestEnvelope<R: AsyncRuntime> {
    Test(TestMessage, Option<Responder<R, TestMessage>>),
}

impl<R: AsyncRuntime> Envelope<R> for TestEnvelope<R> {
    fn message_name(&self) -> MessageName {
        match self {
            Self::Test(_, _) => TestMessage::name(),
        }
    }

    fn supported_messages() -> HashSet<MessageName> {
        let mut res = HashSet::new();
        res.insert(TestMessage::name());

        res
    }
}

impl<R, LA> HandleBy<R, LA> for TestEnvelope<R>
where
    R: AsyncRuntime,
    LA: Actor<R> + MessageHandler<R, TestMessage>,
    <LA as Actor<R>>::VirtualActor: VirtualActor<Envelope<R> = Self>,
{
    async fn handle_by(
        self,
        actor: &mut LA,
        ctx: &ActorContext<R>,
    ) -> Result<(), MessageProcessingError> {
        match self {
            Self::Test(message, responder) => {
                actor.handle_with_response(message, responder, ctx).await
            }
        }
    }
}

impl<R: AsyncRuntime> FromMessage<R, TestMessage> for TestEnvelope<R> {
    fn from_message(message: TestMessage, result: Option<Responder<R, TestMessage>>) -> Self {
        Self::Test(message, result)
    }
}
