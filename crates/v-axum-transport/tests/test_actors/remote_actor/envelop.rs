use std::collections::HashSet;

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

use super::{CalculateMessage, SetStateMessage};

pub enum TestEnvelope<R: AsyncRuntime> {
    Calculate(EnvelopeTuple<R, CalculateMessage>),
    SetState(EnvelopeTuple<R, SetStateMessage>),
}

impl<R: AsyncRuntime> MessageEnvelope<R> for TestEnvelope<R> {
    fn message_name(&self) -> MessageName {
        match self {
            Self::Calculate(_) => CalculateMessage::name(),
            Self::SetState(_) => SetStateMessage::name(),
        }
    }

    fn request_context(&self) -> &v_core::context::RequestContext<R> {
        match self {
            Self::Calculate((msg, _)) => &msg.request_context,
            Self::SetState((msg, _)) => &msg.request_context,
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
            Self::Calculate(tuple) => Some(remote.send_tuple::<CalculateMessage>(tuple).await),
            Self::SetState(tuple) => Some(remote.send_tuple::<SetStateMessage>(tuple).await),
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
            Self::Calculate((message, responder)) => {
                actor.handle_with_response(message, responder, ctx).await
            }
            Self::SetState((message, responder)) => {
                actor.handle_with_response(message, responder, ctx).await
            }
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, CalculateMessage>> for TestEnvelope<R> {
    fn from(value: EnvelopeTuple<R, CalculateMessage>) -> Self {
        Self::Calculate(value)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, CalculateMessage>> for TestEnvelope<R> {
    type Error = Self;

    #[allow(clippy::match_wildcard_for_single_variants)]
    fn try_into(self) -> Result<EnvelopeTuple<R, CalculateMessage>, Self::Error> {
        match self {
            Self::Calculate(tuple) => Ok(tuple),
            _ => Err(self),
        }
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, SetStateMessage>> for TestEnvelope<R> {
    fn from(value: EnvelopeTuple<R, SetStateMessage>) -> Self {
        Self::SetState(value)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, SetStateMessage>> for TestEnvelope<R> {
    type Error = Self;

    #[allow(clippy::match_wildcard_for_single_variants)]
    fn try_into(self) -> Result<EnvelopeTuple<R, SetStateMessage>, Self::Error> {
        match self {
            Self::SetState(tuple) => Ok(tuple),
            _ => Err(self),
        }
    }
}
