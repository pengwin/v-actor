use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::Actor,
    context::ActorContext,
    message::{
        EnvelopeTuple, HandleBy, Message, MessageEnvelope, MessageHandler, MessageProcessingError,
    },
    virtual_actor::VirtualActor,
};

pub struct DefaultEnvelope<R: AsyncRuntime>(pub EnvelopeTuple<R, ()>);

impl<R: AsyncRuntime> MessageEnvelope<R> for DefaultEnvelope<R> {
    fn message_name(&self) -> v_core::message::MessageName {
        <() as Message>::name()
    }

    fn supported_messages() -> std::collections::HashSet<v_core::message::MessageName> {
        let mut messages = std::collections::HashSet::new();
        messages.insert(<() as Message>::name());
        messages
    }

    fn register_remotes<T, A>(t: T) -> T
    where
        T: v_core::transport::TransportRegistry<R>,
        A: v_core::virtual_actor::VirtualActor<Envelope<R> = Self>,
    {
        t
    }

    fn try_handle_by_remote<A, T>(
        self,
        _: &T,
    ) -> impl Future<Output = Option<Result<(), v_core::virtual_actor::ActorAddressError>>> + Send
    where
        A: v_core::virtual_actor::VirtualActor<Envelope<R> = Self>,
        T: v_core::transport::RemoteActorAddr<R, A>,
    {
        std::future::ready(None)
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
        actor.handle_with_response((), self.0.1, ctx).await
    }
}
