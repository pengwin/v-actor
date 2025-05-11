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

use super::{CalculateMessage, SetStateMessage};

pub enum TestEnvelope<R: AsyncRuntime> {
    Calculate(CalculateMessage, Option<Responder<R, CalculateMessage>>),
    SetState(SetStateMessage, Option<Responder<R, SetStateMessage>>),
}

impl<R: AsyncRuntime> MessageEnvelope<R> for TestEnvelope<R> {
    fn message_name(&self) -> MessageName {
        match self {
            Self::Calculate(_, _) => CalculateMessage::name(),
            Self::SetState(_, _) => SetStateMessage::name(),
        }
    }

    fn supported_messages() -> HashSet<MessageName> {
        let mut res = HashSet::new();
        res.insert(CalculateMessage::name());
        res.insert(SetStateMessage::name());

        res
    }

    fn register_remotes<T, A>(t: T) -> T
    where
        T: TransportRegistry<R>,
        A: VirtualActor<Envelope<R> = Self>,
    {
        t.register::<A, CalculateMessage>()
            .register::<A, SetStateMessage>()
    }

    #[allow(clippy::match_wildcard_for_single_variants)]
    async fn try_handle_by_remote<A, T>(self, remote: &T) -> Option<Result<(), ActorAddressError>>
    where
        A: VirtualActor<Envelope<R> = Self>,
        T: RemoteActorAddr<R, A>,
    {
        match self {
            Self::Calculate(message, responder) => Some(
                remote
                    .send_tuple::<CalculateMessage>((message, responder))
                    .await,
            ),
            Self::SetState(message, responder) => Some(
                remote
                    .send_tuple::<SetStateMessage>((message, responder))
                    .await,
            ),
        }
    }
}

impl<R, LA> HandleBy<R, LA> for TestEnvelope<R>
where
    R: AsyncRuntime,
    LA: Actor<R> + MessageHandler<R, CalculateMessage> + MessageHandler<R, SetStateMessage>,
    <LA as Actor<R>>::VirtualActor: VirtualActor<Envelope<R> = Self>,
{
    async fn handle_by(
        self,
        actor: &mut LA,
        ctx: &ActorContext<R, LA::VirtualActor>,
    ) -> Result<(), MessageProcessingError> {
        match self {
            Self::Calculate(message, responder) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::SetState(message, responder) => {
                actor.handle_with_response(message, responder, ctx).await
            }
        }
    }
}

impl<R: AsyncRuntime> From<(CalculateMessage, Option<Responder<R, CalculateMessage>>)>
    for TestEnvelope<R>
{
    fn from(value: (CalculateMessage, Option<Responder<R, CalculateMessage>>)) -> Self {
        Self::Calculate(value.0, value.1)
    }
}

impl<R: AsyncRuntime> TryInto<(CalculateMessage, Option<Responder<R, CalculateMessage>>)>
    for TestEnvelope<R>
{
    type Error = Self;

    #[allow(clippy::match_wildcard_for_single_variants)]
    fn try_into(
        self,
    ) -> Result<(CalculateMessage, Option<Responder<R, CalculateMessage>>), Self::Error> {
        match self {
            Self::Calculate(message, result) => Ok((message, result)),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<(SetStateMessage, Option<Responder<R, SetStateMessage>>)>
    for TestEnvelope<R>
{
    fn from(value: (SetStateMessage, Option<Responder<R, SetStateMessage>>)) -> Self {
        Self::SetState(value.0, value.1)
    }
}

impl<R: AsyncRuntime> TryInto<(SetStateMessage, Option<Responder<R, SetStateMessage>>)>
    for TestEnvelope<R>
{
    type Error = Self;

    #[allow(clippy::match_wildcard_for_single_variants)]
    fn try_into(
        self,
    ) -> Result<(SetStateMessage, Option<Responder<R, SetStateMessage>>), Self::Error> {
        match self {
            Self::SetState(message, result) => Ok((message, result)),
            _ => Err(self),
        }
    }
}
