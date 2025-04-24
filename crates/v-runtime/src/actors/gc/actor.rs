use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{Actor, ActorWithId},
    context::ActorContext,
    message::{MessageProcessingError, Responder},
};

use super::{
    factory::GcActorFactory,
    garbage_collector::GarbageCollector,
    messages::{AddAnyActorMessage, GcActorsMessage, GetAnyStatsMessage},
    virtual_actor::GcVirtualActor,
};

/// Actor that handles garbage collection of virtual actors.
pub struct GcActor<R: AsyncRuntime> {
    id: String,
    collector: Option<Box<dyn GarbageCollector<R>>>,
}

impl<R: AsyncRuntime> GcActor<R> {
    pub(crate) fn new(id: String) -> Self {
        Self {
            id,
            collector: None,
        }
    }
}

impl<R: AsyncRuntime> ActorWithId<R, String> for GcActor<R> {
    fn id(&self) -> &String {
        &self.id
    }
}

impl<R: AsyncRuntime> Actor<R> for GcActor<R> {
    type VirtualActor = GcVirtualActor;

    type Factory = GcActorFactory<R>;

    fn name() -> v_core::virtual_actor::ActorName {
        stringify!(GcActor)
    }
}

impl<R: AsyncRuntime> GcActor<R> {
    #[allow(clippy::future_not_send)]
    pub(super) async fn add_actor(
        &mut self,
        boxed_msg: Box<dyn AddAnyActorMessage<R>>,
        ctx: &ActorContext<R, GcVirtualActor>,
    ) -> Result<(), MessageProcessingError> {
        if let Some(collector) = &mut self.collector {
            return collector.add_actor(&self.id, boxed_msg, ctx).await;
        }

        // setup collector if received message the first time
        let mut collector = boxed_msg.create_collector();
        let res = collector.add_actor(&self.id, boxed_msg, ctx).await;
        if let Err(MessageProcessingError::InvalidMessage(msg)) = &res {
            eprintln!("Failed to add actor: {msg}");
            return res;
        }
        self.collector = Some(collector);
        res
    }

    #[allow(clippy::future_not_send)]
    pub(super) async fn gc_actors(
        &mut self,
        msg: GcActorsMessage,
        responder: Option<Responder<R, GcActorsMessage>>,
        ctx: &ActorContext<R, GcVirtualActor>,
    ) -> Result<(), MessageProcessingError> {
        let Some(collector) = &mut self.collector else {
            eprintln!("No garbage collector found");
            return Ok(());
        };

        collector.gc_actors(msg, responder, ctx).await
    }

    /// Collect stats of actors.
    pub(super) fn collect_stats(
        &self,
        mut boxed_msg: Box<dyn GetAnyStatsMessage<R>>,
    ) -> Result<(), MessageProcessingError> {
        let Some(collector) = &self.collector else {
            return boxed_msg.send_empty_response();
        };

        collector.collect_stats(boxed_msg)
    }
}
