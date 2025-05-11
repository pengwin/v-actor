use std::{collections::HashSet, future};

use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::Actor,
    context::ActorContext,
    message::{
        EnvelopeTuple, HandleBy, Message, MessageEnvelope, MessageHandler, MessageName, MessageProcessingError,
    },
    transport::{RemoteActorAddr, TransportRegistry},
    virtual_actor::{ActorAddressError, VirtualActor},
};

use super::{IncrementMessage, TestMessage};

pub enum TestEnvelope<R: AsyncRuntime> {
    Test(EnvelopeTuple<R, TestMessage>),
    Increment(EnvelopeTuple<R, IncrementMessage>),
}

impl<R: AsyncRuntime> MessageEnvelope<R> for TestEnvelope<R> {
    fn message_name(&self) -> MessageName {
        match self {
            Self::Test(_) => TestMessage::name(),
            Self::Increment(_) => IncrementMessage::name(),
        }
    }

    fn request_context(&self) -> &v_core::context::RequestContext<R> {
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
        T: TransportRegistry<R>,
        A: VirtualActor<Envelope<R> = Self>,
    {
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
    LA: Actor<R> + MessageHandler<R, TestMessage> + MessageHandler<R, IncrementMessage>,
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
            Self::Increment((message, responder)) => {
                actor.handle_with_response(message, responder, ctx).await
            }
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, TestMessage>> for TestEnvelope<R> {
    fn from(value: EnvelopeTuple<R, TestMessage>) -> Self {
        Self::Test((value.0, value.1))
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, TestMessage>>
    for TestEnvelope<R>
{
    type Error = Self;

    fn try_into(self) -> Result<EnvelopeTuple<R, TestMessage>, Self::Error> {
        match self {
            Self::Test((message, result)) => Ok((message, result)),
            Self::Increment((_, _)) => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, IncrementMessage>>
    for TestEnvelope<R>
{
    fn from(value: EnvelopeTuple<R, IncrementMessage>) -> Self {
        Self::Increment((value.0, value.1))
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, IncrementMessage>>
    for TestEnvelope<R>
{
    type Error = Self;

    fn try_into(
        self,
    ) -> Result<EnvelopeTuple<R, IncrementMessage>, Self::Error> {
        match self {
            Self::Increment((message, result)) => Ok((message, result)),
            Self::Test((_, _)) => Err(self),
        }
    }
}
