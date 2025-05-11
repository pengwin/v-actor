use std::collections::HashSet;

use crate::{
    actor::Actor,
    context::{ActorContext, RequestContext},
    message::{
        EnvelopeTuple, HandleBy, Message, MessageEnvelope, MessageHandler, MessageName,
        MessageProcessingError,
    },
    transport::{RemoteActorAddr, TransportRegistry},
    virtual_actor::{ActorAddressError, VirtualActor},
};
use v_async_runtime::AsyncRuntime;

/// Default envelope for actors which process `()` message.
pub struct DefaultEnvelope<R: AsyncRuntime>(pub EnvelopeTuple<R, ()>);

impl<R: AsyncRuntime> MessageEnvelope<R> for DefaultEnvelope<R> {
    fn message_name(&self) -> MessageName {
        <() as Message>::name()
    }

    fn supported_messages() -> HashSet<MessageName> {
        let mut messages = std::collections::HashSet::new();
        messages.insert(<() as Message>::name());
        messages
    }

    fn request_context(&self) -> &RequestContext<R> {
        &self.0.0.request_context
    }

    fn register_remotes<T, A>(t: T) -> T
    where
        T: TransportRegistry<R>,
        A: VirtualActor<Envelope<R> = Self>,
    {
        t.register::<A, ()>()
    }

    async fn try_handle_by_remote<A, T>(self, remote: &T) -> Option<Result<(), ActorAddressError>>
    where
        A: VirtualActor<Envelope<R> = Self>,
        T: RemoteActorAddr<R, A>,
    {
        Some(remote.send_tuple::<()>(self.0).await)
    }
}

impl<R: AsyncRuntime> From<EnvelopeTuple<R, ()>> for DefaultEnvelope<R> {
    fn from(value: EnvelopeTuple<R, ()>) -> Self {
        Self(value)
    }
}

impl<R: AsyncRuntime> TryInto<EnvelopeTuple<R, ()>> for DefaultEnvelope<R> {
    type Error = Self;

    #[allow(clippy::match_wildcard_for_single_variants)]
    fn try_into(self) -> Result<EnvelopeTuple<R, ()>, Self::Error> {
        Ok(self.0)
    }
}

impl<R, LA> HandleBy<R, LA> for DefaultEnvelope<R>
where
    R: AsyncRuntime,
    LA: Actor<R> + MessageHandler<R, ()>,
    <LA as Actor<R>>::VirtualActor: VirtualActor<Envelope<R> = Self>,
{
    async fn handle_by(
        self,
        actor: &mut LA,
        ctx: &ActorContext<R, LA::VirtualActor>,
    ) -> Result<(), MessageProcessingError> {
        actor.handle_with_response(self.0.0, self.0.1, ctx).await
    }
}
