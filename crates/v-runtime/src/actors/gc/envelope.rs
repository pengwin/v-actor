use std::collections::HashSet;

use v_async_runtime::AsyncRuntime;
use v_core::{
    context::ActorContext,
    message::{
        Envelope, FromMessage, HandleBy, Message, MessageHandler, MessageProcessingError,
        Responder, TransportRegistry,
    },
    virtual_actor::VirtualActor,
};

use super::{
    GcActor,
    messages::{AddActorMessage, GcActorsMessage, GetStatsMessage},
    virtual_actor::GcVirtualActor,
};

/// Envelope for garbage collector actor messages.
pub enum GcActorEnvelope<R: AsyncRuntime, A: VirtualActor> {
    /// Message to add an actor to the garbage collector.
    AddActor(
        AddActorMessage<R, A>,
        Option<Responder<R, AddActorMessage<R, A>>>,
    ),
    /// Message to trigger garbage collection.
    GcActors(GcActorsMessage, Option<Responder<R, GcActorsMessage>>),
    /// Message to get statistics about the garbage collector.
    GetStats(
        GetStatsMessage<R, A>,
        Option<Responder<R, GetStatsMessage<R, A>>>,
    ),
}

impl<R: AsyncRuntime, A: VirtualActor> Envelope<R> for GcActorEnvelope<R, A> {
    fn message_name(&self) -> v_core::message::MessageName {
        match self {
            Self::AddActor(_, _) => <AddActorMessage<R, A> as Message>::name(),
            Self::GcActors(_, _) => <GcActorsMessage as Message>::name(),
            Self::GetStats(_, _) => <GetStatsMessage<R, A> as Message>::name(),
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
        T: TransportRegistry<R, A2>,
        A2: VirtualActor<Envelope<R> = Self>,
    {
        t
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
            Self::AddActor(msg, responder) => {
                actor.handle(msg, ctx).await;
                if let Some(sender) = responder {
                    sender.respond(Ok(()))?;
                }
                Ok(())
            }
            Self::GcActors(msg, responder) => {
                actor.handle(msg, ctx).await;
                if let Some(sender) = responder {
                    sender.respond(Ok(()))?;
                }
                Ok(())
            }
            Self::GetStats(msg, responder) => {
                let res = actor.handle(msg, ctx).await;
                if let Some(sender) = responder {
                    sender.respond(Ok(res))?;
                }
                Ok(())
            }
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> FromMessage<R, AddActorMessage<R, A>>
    for GcActorEnvelope<R, A>
{
    fn from_message(
        message: AddActorMessage<R, A>,
        responder: Option<Responder<R, AddActorMessage<R, A>>>,
    ) -> Self {
        Self::AddActor(message, responder)
    }

    fn try_into_message(
        self,
    ) -> Result<
        (
            AddActorMessage<R, A>,
            Option<Responder<R, AddActorMessage<R, A>>>,
        ),
        Self,
    > {
        if let Self::AddActor(msg, responder) = self {
            Ok((msg, responder))
        } else {
            Err(self)
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> FromMessage<R, GcActorsMessage> for GcActorEnvelope<R, A> {
    fn from_message(
        message: GcActorsMessage,
        responder: Option<Responder<R, GcActorsMessage>>,
    ) -> Self {
        Self::GcActors(message, responder)
    }

    fn try_into_message(
        self,
    ) -> Result<(GcActorsMessage, Option<Responder<R, GcActorsMessage>>), Self> {
        if let Self::GcActors(msg, responder) = self {
            Ok((msg, responder))
        } else {
            Err(self)
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> FromMessage<R, GetStatsMessage<R, A>>
    for GcActorEnvelope<R, A>
{
    fn from_message(
        message: GetStatsMessage<R, A>,
        responder: Option<Responder<R, GetStatsMessage<R, A>>>,
    ) -> Self {
        Self::GetStats(message, responder)
    }

    fn try_into_message(
        self,
    ) -> Result<
        (
            GetStatsMessage<R, A>,
            Option<Responder<R, GetStatsMessage<R, A>>>,
        ),
        Self,
    > {
        if let Self::GetStats(msg, responder) = self {
            Ok((msg, responder))
        } else {
            Err(self)
        }
    }
}
