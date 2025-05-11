use std::collections::HashSet;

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

use super::{IncrementMessage, SendRemoteMessage, TestMessage};

pub enum TestEnvelope<R: AsyncRuntime> {
    Test(EnvelopeTuple<R, TestMessage>),
    Increment(EnvelopeTuple<R, IncrementMessage>),
    SendRemote(EnvelopeTuple<R, SendRemoteMessage>),
}

impl<R: AsyncRuntime> MessageEnvelope<R> for TestEnvelope<R> {
    fn message_name(&self) -> MessageName {
        match self {
            Self::Test(_) => TestMessage::name(),
            Self::Increment(_) => IncrementMessage::name(),
            Self::SendRemote(_) => SendRemoteMessage::name(),
        }
    }

    fn request_context(&self) -> &v_core::context::RequestContext<R> {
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
        T: TransportRegistry<R>,
        A: VirtualActor<Envelope<R> = Self>,
    {
        t.register::<A, TestMessage>()
            .register::<A, IncrementMessage>()
            .register::<A, SendRemoteMessage>()
    }

    #[allow(clippy::match_wildcard_for_single_variants)]
    async fn try_handle_by_remote<A, T>(self, remote: &T) -> Option<Result<(), ActorAddressError>>
    where
        A: VirtualActor<Envelope<R> = Self>,
        T: RemoteActorAddr<R, A>,
    {
        match self {
            Self::Test(t) => Some(remote.send_tuple::<TestMessage>(t).await),
            Self::SendRemote(t) => Some(remote.send_tuple::<SendRemoteMessage>(t).await),
            _ => None,
        }
    }
}

impl<R, LA> HandleBy<R, LA> for TestEnvelope<R>
where
    R: AsyncRuntime,
    LA: Actor<R>
        + MessageHandler<R, TestMessage>
        + MessageHandler<R, IncrementMessage>
        + MessageHandler<R, SendRemoteMessage>,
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
            Self::SendRemote((message, responder)) => {
                actor.handle_with_response(message, responder, ctx).await
            }
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, TestMessage>> for TestEnvelope<R> {
    fn from(value: EnvelopeTuple<R, TestMessage>) -> Self {
        Self::Test(value)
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

impl<R: AsyncRuntime> From<EnvelopeTuple<R, IncrementMessage>> for TestEnvelope<R> {
    fn from(value: EnvelopeTuple<R, IncrementMessage>) -> Self {
        Self::Increment(value)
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

impl<R: AsyncRuntime> From<EnvelopeTuple<R, SendRemoteMessage>> for TestEnvelope<R> {
    fn from(value: EnvelopeTuple<R, SendRemoteMessage>) -> Self {
        Self::SendRemote(value)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, SendRemoteMessage>> for TestEnvelope<R> {
    type Error = Self;

    fn try_into(
        self,
    ) -> Result<EnvelopeTuple<R, SendRemoteMessage>, Self::Error> {
        match self {
            Self::SendRemote(t) => Ok(t),
            _ => Err(self),
        }
    }
}
