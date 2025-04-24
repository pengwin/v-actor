use std::collections::HashSet;

use v_async_runtime::AsyncRuntime;
use v_core::{
    context::ActorContext,
    message::{Envelope, FromMessage, HandleBy, Message, MessageProcessingError, Responder},
    virtual_actor::VirtualActor,
};

use super::{
    GcActor,
    messages::{
        AddActorMessage, AddAnyActorMessage, GcActorsMessage, GetAnyStatsMessage, GetStatsMessage,
    },
    virtual_actor::GcVirtualActor,
};

pub enum GcActorEnvelope<R: AsyncRuntime> {
    AddActor(Box<dyn AddAnyActorMessage<R>>),
    GcActors(GcActorsMessage, Option<Responder<R, GcActorsMessage>>),
    GetStats(Box<dyn GetAnyStatsMessage<R>>),
}

impl<R: AsyncRuntime> Envelope<R> for GcActorEnvelope<R> {
    fn message_name(&self) -> v_core::message::MessageName {
        match self {
            Self::AddActor(_) => <AddActorMessage<R, GcVirtualActor> as Message>::name(),
            Self::GcActors(_, _) => <GcActorsMessage as Message>::name(),
            Self::GetStats(_) => <GetStatsMessage<R, GcVirtualActor> as Message>::name(),
        }
    }

    fn supported_messages() -> HashSet<v_core::message::MessageName> {
        let mut set = HashSet::new();
        set.insert(<AddActorMessage<R, GcVirtualActor> as Message>::name());
        set.insert(<GcActorsMessage as Message>::name());
        set.insert(<GetStatsMessage<R, GcVirtualActor> as Message>::name());
        set
    }
}

impl<R> HandleBy<R, GcActor<R>> for GcActorEnvelope<R>
where
    R: AsyncRuntime,
{
    #[allow(clippy::future_not_send)]
    async fn handle_by(
        self,
        actor: &mut GcActor<R>,
        ctx: &ActorContext<R, GcVirtualActor>,
    ) -> Result<(), MessageProcessingError> {
        match self {
            Self::AddActor(boxed_msg) => actor.add_actor(boxed_msg, ctx).await,
            Self::GcActors(msg, responder) => actor.gc_actors(msg, responder, ctx).await,
            Self::GetStats(boxed_msg) => actor.collect_stats(boxed_msg),
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> FromMessage<R, AddActorMessage<R, A>>
    for GcActorEnvelope<R>
{
    fn from_message(
        message: AddActorMessage<R, A>,
        responder: Option<Responder<R, AddActorMessage<R, A>>>,
    ) -> Self {
        Self::AddActor(message.box_any(responder))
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
        // Doesn't support casting to message
        Err(self)
    }
}

impl<R: AsyncRuntime> FromMessage<R, GcActorsMessage> for GcActorEnvelope<R> {
    fn from_message(
        message: GcActorsMessage,
        responder: Option<Responder<R, GcActorsMessage>>,
    ) -> Self {
        Self::GcActors(message, responder)
    }

    fn try_into_message(
        self,
    ) -> Result<(GcActorsMessage, Option<Responder<R, GcActorsMessage>>), Self> {
        // Doesn't support casting to message
        Err(self)
    }
}

impl<R: AsyncRuntime, A: VirtualActor> FromMessage<R, GetStatsMessage<R, A>>
    for GcActorEnvelope<R>
{
    fn from_message(
        message: GetStatsMessage<R, A>,
        responder: Option<Responder<R, GetStatsMessage<R, A>>>,
    ) -> Self {
        Self::GetStats(message.box_any(responder))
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
        // Doesn't support casting to message
        Err(self)
    }
}
