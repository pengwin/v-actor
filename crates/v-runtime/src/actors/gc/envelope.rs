use std::{collections::HashSet, future};

use v_async_runtime::AsyncRuntime;
use v_core::{
    context::ActorContext,
    message::{
        EnvelopeTuple, HandleBy, Message, MessageEnvelope, MessageHandler, MessageProcessingError,
    },
    transport::{RemoteActorAddr, TransportRegistry},
    virtual_actor::{ActorAddressError, VirtualActor},
};

use super::{
    GcActor,
    messages::{AddActorMessage, GcActorsMessage, GetStatsMessage},
    virtual_actor::GcVirtualActor,
};

/// Envelope for garbage collector actor messages.
pub enum GcActorEnvelope<R: AsyncRuntime, A: VirtualActor> {
    /// Message to add an actor to the garbage collector.
    AddActor(EnvelopeTuple<R, AddActorMessage<R, A>>),
    /// Message to trigger garbage collection.
    GcActors(EnvelopeTuple<R, GcActorsMessage>),
    /// Message to get statistics about the garbage collector.
    GetStats(EnvelopeTuple<R, GetStatsMessage<R, A>>),
}

impl<R: AsyncRuntime, A: VirtualActor> MessageEnvelope<R> for GcActorEnvelope<R, A> {
    fn message_name(&self) -> v_core::message::MessageName {
        match self {
            Self::AddActor(_) => <AddActorMessage<R, A> as Message>::name(),
            Self::GcActors(_) => <GcActorsMessage as Message>::name(),
            Self::GetStats(_) => <GetStatsMessage<R, A> as Message>::name(),
        }
    }

    fn request_context(&self) -> &v_core::context::RequestContext<R> {
        match self {
            Self::AddActor(msg) => &msg.0.request_context,
            Self::GcActors(msg) => &msg.0.request_context,
            Self::GetStats(msg) => &msg.0.request_context,
        }
    }

    fn supported_messages() -> HashSet<v_core::message::MessageName> {
        let mut set = HashSet::new();
        set.insert(<AddActorMessage<R, A> as Message>::name());
        set.insert(<GcActorsMessage as Message>::name());
        set.insert(<GetStatsMessage<R, A> as Message>::name());
        set
    }

    fn register_remotes<T, A2>(t: T) -> T
    where
        T: TransportRegistry<R>,
        A2: VirtualActor<Envelope<R> = Self>,
    {
        t
    }

    fn try_handle_by_remote<A2: VirtualActor, T: RemoteActorAddr<R, A2>>(
        self,
        _: &T,
    ) -> impl Future<Output = Option<Result<(), ActorAddressError>>> {
        future::ready(None)
    }
}

impl<R, A> HandleBy<R, GcActor<R, A>> for GcActorEnvelope<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    #[allow(clippy::future_not_send)]
    async fn handle_by(
        self,
        actor: &mut GcActor<R, A>,
        ctx: &ActorContext<R, GcVirtualActor<A>>,
    ) -> Result<(), MessageProcessingError> {
        match self {
            Self::AddActor((msg, responder)) => {
                actor.handle(msg, ctx).await;
                if let Some(sender) = responder {
                    sender.respond(Ok(()))?;
                }
                Ok(())
            }
            Self::GcActors((msg, responder)) => {
                actor.handle(msg, ctx).await;
                if let Some(sender) = responder {
                    sender.respond(Ok(()))?;
                }
                Ok(())
            }
            Self::GetStats((msg, responder)) => {
                let res = actor.handle(msg, ctx).await;
                if let Some(sender) = responder {
                    sender.respond(Ok(res))?;
                }
                Ok(())
            }
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> From<EnvelopeTuple<R, AddActorMessage<R, A>>>
    for GcActorEnvelope<R, A>
{
    fn from(t: EnvelopeTuple<R, AddActorMessage<R, A>>) -> Self {
        Self::AddActor(t)
    }
}

impl<R: AsyncRuntime, A: VirtualActor> TryInto<EnvelopeTuple<R, AddActorMessage<R, A>>>
    for GcActorEnvelope<R, A>
{
    type Error = Self;
    fn try_into(self) -> Result<EnvelopeTuple<R, AddActorMessage<R, A>>, Self> {
        if let Self::AddActor((msg, responder)) = self {
            Ok((msg, responder))
        } else {
            Err(self)
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> From<EnvelopeTuple<R, GcActorsMessage>>
    for GcActorEnvelope<R, A>
{
    fn from(t: EnvelopeTuple<R, GcActorsMessage>) -> Self {
        Self::GcActors(t)
    }
}

impl<R: AsyncRuntime, A: VirtualActor> TryInto<EnvelopeTuple<R, GcActorsMessage>>
    for GcActorEnvelope<R, A>
{
    type Error = Self;
    fn try_into(self) -> Result<EnvelopeTuple<R, GcActorsMessage>, Self> {
        if let Self::GcActors((msg, responder)) = self {
            Ok((msg, responder))
        } else {
            Err(self)
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> From<EnvelopeTuple<R, GetStatsMessage<R, A>>>
    for GcActorEnvelope<R, A>
{
    fn from(t: EnvelopeTuple<R, GetStatsMessage<R, A>>) -> Self {
        Self::GetStats(t)
    }
}

impl<R: AsyncRuntime, A: VirtualActor> TryInto<EnvelopeTuple<R, GetStatsMessage<R, A>>>
    for GcActorEnvelope<R, A>
{
    type Error = Self;
    fn try_into(self) -> Result<EnvelopeTuple<R, GetStatsMessage<R, A>>, Self> {
        if let Self::GetStats((msg, responder)) = self {
            Ok((msg, responder))
        } else {
            Err(self)
        }
    }
}
