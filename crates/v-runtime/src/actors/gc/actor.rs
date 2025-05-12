use std::time::Duration;

use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{Actor, ActorWithId},
    context::{ActorContext, MessageContext},
    message::{Message, MessageHandler},
    registry::WeakVirtualActorRegistry,
    virtual_actor::{ActorName, VirtualActor},
};

use super::{
    AddActorMessage, GetStatsMessage, garbage_collector::GarbageCollectorForActor,
    messages::GcActorsMessage, virtual_actor::GcVirtualActor,
};

/// Actor that handles garbage collection of virtual actors.
pub struct GcActor<R: AsyncRuntime, A: VirtualActor> {
    id: ActorName,
    collector: GarbageCollectorForActor<R, A>,
}

impl<R: AsyncRuntime, A: VirtualActor> ActorWithId<R, ActorName> for GcActor<R, A> {
    fn id(&self) -> &ActorName {
        &self.id
    }
}

impl<R: AsyncRuntime, A: VirtualActor> GcActor<R, A> {
    pub(crate) fn new(
        id: ActorName,
        idle_timeout: Duration,
        gc_period: Duration,
        actor_registry: &WeakVirtualActorRegistry<R>,
    ) -> Self {
        Self {
            id,
            collector: GarbageCollectorForActor::new(idle_timeout, gc_period, actor_registry),
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> Actor<R> for GcActor<R, A> {
    type VirtualActor = GcVirtualActor<A>;

    fn name() -> ActorName {
        ActorName::from(format!("{}<{}>", stringify!(GcActor), A::name()))
    }
}

impl<R: AsyncRuntime, A: VirtualActor> MessageHandler<R, AddActorMessage<R, A>> for GcActor<R, A> {
    async fn handle(
        &mut self,
        msg: MessageContext<R, AddActorMessage<R, A>>,
        ctx: &ActorContext<R, Self::VirtualActor>,
    ) {
        self.collector.add_actor(msg, ctx).await;
    }
}

impl<R: AsyncRuntime, A: VirtualActor> MessageHandler<R, GcActorsMessage> for GcActor<R, A> {
    async fn handle(
        &mut self,
        msg: MessageContext<R, GcActorsMessage>,
        ctx: &ActorContext<R, Self::VirtualActor>,
    ) {
        self.collector.gc_actors(&msg, ctx);
    }
}

impl<R: AsyncRuntime, A: VirtualActor> MessageHandler<R, GetStatsMessage<R, A>> for GcActor<R, A> {
    async fn handle(
        &mut self,
        _: MessageContext<R, GetStatsMessage<R, A>>,
        _: &ActorContext<R, Self::VirtualActor>,
    ) -> <GetStatsMessage<R, A> as Message>::Result {
        self.collector.collect_stats()
    }
}
