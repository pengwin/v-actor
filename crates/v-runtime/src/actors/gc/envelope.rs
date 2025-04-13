use std::collections::HashSet;

use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::Actor,
    message::{
        Envelope, FromMessage, HandleBy, Message, MessageHandler, MessageProcessingError, Responder,
    },
    virtual_actor::VirtualActor,
};

use super::messages::{AddActorMessage, GcActorsMessage, GetStatsMessage};

pub enum GcActorEnvelope<R: AsyncRuntime, A: VirtualActor> {
    AddActor(
        AddActorMessage<R, A>,
        Option<Responder<R, AddActorMessage<R, A>>>,
    ),
    GcActors(GcActorsMessage, Option<Responder<R, GcActorsMessage>>),
    GetStats(GetStatsMessage<A>, Option<Responder<R, GetStatsMessage<A>>>),
}

impl<R: AsyncRuntime, A: VirtualActor> Envelope<R> for GcActorEnvelope<R, A> {
    fn message_name(&self) -> v_core::message::MessageName {
        match self {
            Self::AddActor(_, _) => <AddActorMessage<R, A> as Message>::name(),
            Self::GcActors(_, _) => <GcActorsMessage as Message>::name(),
            Self::GetStats(_, _) => <GetStatsMessage<A> as Message>::name(),
        }
    }

    fn supported_messages() -> HashSet<v_core::message::MessageName> {
        let mut set = HashSet::new();
        set.insert(<AddActorMessage<R, A> as Message>::name());
        set.insert(<GcActorsMessage as Message>::name());
        set.insert(<GetStatsMessage<A> as Message>::name());
        set
    }
}

impl<R, A, LA> HandleBy<R, LA> for GcActorEnvelope<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
    <LA as Actor<R>>::VirtualActor: VirtualActor<Envelope<R> = Self>,
    LA: Actor<R>
        + MessageHandler<R, AddActorMessage<R, A>>
        + MessageHandler<R, GcActorsMessage>
        + MessageHandler<R, GetStatsMessage<A>>,
{
    async fn handle_by(
        self,
        actor: &mut LA,
        ctx: &v_core::context::ActorContext<R>,
    ) -> Result<(), MessageProcessingError> {
        match self {
            Self::AddActor(msg, responder) => actor.handle_with_response(msg, responder, ctx).await,
            Self::GcActors(msg, responder) => actor.handle_with_response(msg, responder, ctx).await,
            Self::GetStats(msg, responder) => actor.handle_with_response(msg, responder, ctx).await,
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
}

impl<R: AsyncRuntime, A: VirtualActor> FromMessage<R, GcActorsMessage> for GcActorEnvelope<R, A> {
    fn from_message(
        message: GcActorsMessage,
        responder: Option<Responder<R, GcActorsMessage>>,
    ) -> Self {
        Self::GcActors(message, responder)
    }
}

impl<R: AsyncRuntime, A: VirtualActor> FromMessage<R, GetStatsMessage<A>>
    for GcActorEnvelope<R, A>
{
    fn from_message(
        message: GetStatsMessage<A>,
        responder: Option<Responder<R, GetStatsMessage<A>>>,
    ) -> Self {
        Self::GetStats(message, responder)
    }
}
