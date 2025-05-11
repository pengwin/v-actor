use std::collections::HashSet;

use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::Actor,
    context::ActorContext,
    message::{
        HandleBy, Message, MessageEnvelope, MessageHandler, MessageName, MessageProcessingError,
        Responder,
    },
    transport::{RemoteActorAddr, TransportRegistry},
    virtual_actor::{ActorAddressError, VirtualActor},
};

use super::{IncrementMessage, SendRemoteMessage, TestMessage};

pub enum TestEnvelope<R: AsyncRuntime> {
    Test(TestMessage, Option<Responder<R, TestMessage>>),
    Increment(IncrementMessage, Option<Responder<R, IncrementMessage>>),
    SendRemote(SendRemoteMessage, Option<Responder<R, SendRemoteMessage>>),
}

impl<R: AsyncRuntime> MessageEnvelope<R> for TestEnvelope<R> {
    fn message_name(&self) -> MessageName {
        match self {
            Self::Test(_, _) => TestMessage::name(),
            Self::Increment(_, _) => IncrementMessage::name(),
            Self::SendRemote(_, _) => SendRemoteMessage::name(),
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
            Self::Test(message, responder) => {
                Some(remote.send_tuple::<TestMessage>((message, responder)).await)
            }
            Self::SendRemote(message, responder) => Some(
                remote
                    .send_tuple::<SendRemoteMessage>((message, responder))
                    .await,
            ),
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
            Self::Test(message, responder) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::Increment(message, responder) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::SendRemote(message, responder) => {
                actor.handle_with_response(message, responder, ctx).await
            }
        }
    }
}

impl<R: AsyncRuntime> From<(TestMessage, Option<Responder<R, TestMessage>>)> for TestEnvelope<R> {
    fn from(value: (TestMessage, Option<Responder<R, TestMessage>>)) -> Self {
        Self::Test(value.0, value.1)
    }
}

impl<R: AsyncRuntime> TryInto<(TestMessage, Option<Responder<R, TestMessage>>)>
    for TestEnvelope<R>
{
    type Error = Self;

    fn try_into(self) -> Result<(TestMessage, Option<Responder<R, TestMessage>>), Self::Error> {
        match self {
            Self::Test(message, result) => Ok((message, result)),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<(IncrementMessage, Option<Responder<R, IncrementMessage>>)>
    for TestEnvelope<R>
{
    fn from(value: (IncrementMessage, Option<Responder<R, IncrementMessage>>)) -> Self {
        Self::Increment(value.0, value.1)
    }
}

impl<R: AsyncRuntime> TryInto<(IncrementMessage, Option<Responder<R, IncrementMessage>>)>
    for TestEnvelope<R>
{
    type Error = Self;

    fn try_into(
        self,
    ) -> Result<(IncrementMessage, Option<Responder<R, IncrementMessage>>), Self::Error> {
        match self {
            Self::Increment(message, result) => Ok((message, result)),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<(SendRemoteMessage, Option<Responder<R, SendRemoteMessage>>)>
    for TestEnvelope<R>
{
    fn from(value: (SendRemoteMessage, Option<Responder<R, SendRemoteMessage>>)) -> Self {
        Self::SendRemote(value.0, value.1)
    }
}

impl<R: AsyncRuntime> TryInto<(SendRemoteMessage, Option<Responder<R, SendRemoteMessage>>)>
    for TestEnvelope<R>
{
    type Error = Self;

    fn try_into(
        self,
    ) -> Result<(SendRemoteMessage, Option<Responder<R, SendRemoteMessage>>), Self::Error> {
        match self {
            Self::SendRemote(message, result) => Ok((message, result)),
            _ => Err(self),
        }
    }
}
