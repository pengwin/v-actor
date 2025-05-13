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
pub enum GcActorEnvelope< A: VirtualActor> {
    /// Message to add an actor to the garbage collector.
    AddActor(EnvelopeTuple< AddActorMessage< A>>),
    /// Message to trigger garbage collection.
    GcActors(EnvelopeTuple< GcActorsMessage>),
    /// Message to get statistics about the garbage collector.
    GetStats(EnvelopeTuple< GetStatsMessage< A>>),
}

impl< A: VirtualActor> MessageEnvelope for GcActorEnvelope< A> {
    fn message_name(&self) -> v_core::message::MessageName {
        match self {
            Self::AddActor(_) => <AddActorMessage< A> as Message>::name(),
            Self::GcActors(_) => <GcActorsMessage as Message>::name(),
            Self::GetStats(_) => <GetStatsMessage< A> as Message>::name(),
        }
    }

    fn request_context(&self) -> &v_core::context::RequestContext {
        match self {
            Self::AddActor(msg) => &msg.0.request_context,
            Self::GcActors(msg) => &msg.0.request_context,
            Self::GetStats(msg) => &msg.0.request_context,
        }
    }

    fn supported_messages() -> HashSet<v_core::message::MessageName> {
        let mut set = HashSet::new();
        set.insert(<AddActorMessage< A> as Message>::name());
        set.insert(<GcActorsMessage as Message>::name());
        set.insert(<GetStatsMessage< A> as Message>::name());
        set
    }

    fn register_remotes<T, A2>(t: T) -> T
    where
        T: TransportRegistry,
        A2: VirtualActor<Envelope = Self>,
    {
        t
    }

    fn try_handle_by_remote<A2: VirtualActor, T: RemoteActorAddr< A2>>(
        self,
        _: &T,
    ) -> impl Future<Output = Option<Result<(), ActorAddressError>>> {
        future::ready(None)
    }
}

impl< A> HandleBy< GcActor< A>> for GcActorEnvelope< A>
where
    
    A: VirtualActor,
{
    async fn handle_by(
        self,
        actor: &mut GcActor< A>,
        ctx: &ActorContext< GcVirtualActor<A>>,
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

impl< A: VirtualActor> From<EnvelopeTuple< AddActorMessage< A>>>
    for GcActorEnvelope< A>
{
    fn from(t: EnvelopeTuple< AddActorMessage< A>>) -> Self {
        Self::AddActor(t)
    }
}

impl< A: VirtualActor> TryInto<EnvelopeTuple< AddActorMessage< A>>>
    for GcActorEnvelope< A>
{
    type Error = Self;
    fn try_into(self) -> Result<EnvelopeTuple< AddActorMessage< A>>, Self> {
        if let Self::AddActor((msg, responder)) = self {
            Ok((msg, responder))
        } else {
            Err(self)
        }
    }
}

impl< A: VirtualActor> From<EnvelopeTuple< GcActorsMessage>>
    for GcActorEnvelope< A>
{
    fn from(t: EnvelopeTuple< GcActorsMessage>) -> Self {
        Self::GcActors(t)
    }
}

impl< A: VirtualActor> TryInto<EnvelopeTuple< GcActorsMessage>>
    for GcActorEnvelope< A>
{
    type Error = Self;
    fn try_into(self) -> Result<EnvelopeTuple< GcActorsMessage>, Self> {
        if let Self::GcActors((msg, responder)) = self {
            Ok((msg, responder))
        } else {
            Err(self)
        }
    }
}

impl< A: VirtualActor> From<EnvelopeTuple< GetStatsMessage< A>>>
    for GcActorEnvelope< A>
{
    fn from(t: EnvelopeTuple< GetStatsMessage< A>>) -> Self {
        Self::GetStats(t)
    }
}

impl< A: VirtualActor> TryInto<EnvelopeTuple< GetStatsMessage< A>>>
    for GcActorEnvelope< A>
{
    type Error = Self;
    fn try_into(self) -> Result<EnvelopeTuple< GetStatsMessage< A>>, Self> {
        if let Self::GetStats((msg, responder)) = self {
            Ok((msg, responder))
        } else {
            Err(self)
        }
    }
}
