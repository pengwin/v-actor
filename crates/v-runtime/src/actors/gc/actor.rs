use std::time::Duration;

use v_core::{
    actor::{Actor, ActorWithId},
    context::{ActorContext, MessageContext},
    message::{Message, MessageHandler},
    virtual_actor::{ActorName, VirtualActor},
};

use super::{
    AddActorMessage, GetStatsMessage, garbage_collector::GarbageCollectorForActor,
    messages::GcActorsMessage, virtual_actor::GcVirtualActor,
};

/// Actor that handles garbage collection of virtual actors.
pub struct GcActor<A: VirtualActor> {
    id: ActorName,
    collector: GarbageCollectorForActor<A>,
}

impl<A: VirtualActor> ActorWithId<ActorName> for GcActor<A> {
    fn id(&self) -> &ActorName {
        &self.id
    }
}

impl<A: VirtualActor> GcActor<A> {
    /// Creates the garbage collector actor.
    #[must_use]
    pub(crate) fn new(id: ActorName, idle_timeout: Duration, gc_period: Duration) -> Self {
        Self {
            id,
            collector: GarbageCollectorForActor::new(idle_timeout, gc_period),
        }
    }
}

impl<A: VirtualActor> Actor for GcActor<A> {
    type VirtualActor = GcVirtualActor<A>;

    fn name() -> ActorName {
        ActorName::from(format!("{}<{}>", stringify!(GcActor), A::name()))
    }
}

impl<A: VirtualActor> MessageHandler<AddActorMessage<A>> for GcActor<A> {
    async fn handle(
        &mut self,
        msg: MessageContext<AddActorMessage<A>>,
        ctx: &ActorContext<Self::VirtualActor>,
    ) {
        self.collector.add_actor(msg, ctx).await;
    }
}

impl<A: VirtualActor> MessageHandler<GcActorsMessage> for GcActor<A> {
    async fn handle(
        &mut self,
        msg: MessageContext<GcActorsMessage>,
        ctx: &ActorContext<Self::VirtualActor>,
    ) {
        self.collector.gc_actors(&msg, ctx);
    }
}

impl<A: VirtualActor> MessageHandler<GetStatsMessage<A>> for GcActor<A> {
    async fn handle(
        &mut self,
        _: MessageContext<GetStatsMessage<A>>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> <GetStatsMessage<A> as Message>::Result {
        self.collector.collect_stats()
    }
}
