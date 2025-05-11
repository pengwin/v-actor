use std::time::Duration;

use v_async_runtime::AsyncRuntime;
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
pub struct GcActor<R: AsyncRuntime, A: VirtualActor> {
    id: ActorName,
    /// Idle timeout
    /// period of time the actor will wait for a message before shutting down.
    idle_timeout: Duration,
    /// Garbage collection check period
    /// period of time garbage collection actor will check state of this actor
    /// if None it won't be scheduled.
    gc_period: Duration,
    collector: Option<GarbageCollectorForActor<R, A>>,
}

impl<R: AsyncRuntime, A: VirtualActor> ActorWithId<R, ActorName> for GcActor<R, A> {
    fn id(&self) -> &ActorName {
        &self.id
    }
}

impl<R: AsyncRuntime, A: VirtualActor> GcActor<R, A> {
    pub(crate) fn new(id: ActorName, idle_timeout: Duration, gc_period: Duration) -> Self {
        Self {
            id,
            idle_timeout,
            gc_period,
            collector: None,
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
        if self.collector.is_none() {
            self.collector = Some(GarbageCollectorForActor::new(
                self.idle_timeout,
                self.gc_period,
                &msg.message.actor_registry,
            ));
        }

        if let Some(collector) = &mut self.collector {
            collector.add_actor(msg, ctx).await;
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> MessageHandler<R, GcActorsMessage> for GcActor<R, A> {
    async fn handle(&mut self, msg: MessageContext<R, GcActorsMessage>, ctx: &ActorContext<R, Self::VirtualActor>) {
        if let Some(collector) = &mut self.collector {
            collector.gc_actors(&msg, ctx);
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> MessageHandler<R, GetStatsMessage<R, A>> for GcActor<R, A> {
    async fn handle(
        &mut self,
        _: MessageContext<R, GetStatsMessage<R, A>>,
        _: &ActorContext<R, Self::VirtualActor>,
    ) -> <GetStatsMessage<R, A> as Message>::Result {
        if let Some(collector) = &self.collector {
            return collector.collect_stats();
        }
        <GetStatsMessage<R, A> as Message>::Result::default()
    }
}
