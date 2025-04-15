use std::any::Any;

use v_async_runtime::AsyncRuntime;
use v_core::{
    context::WeakActorContext,
    message::{Message, Responder},
    registry::VirtualActorRegistry,
    virtual_actor::VirtualActor,
};

use crate::actors::gc::garbage_collector::{GarbageCollector, GarbageCollectorForActor};

type MessageTuple<R, A> = (
    AddActorMessage<R, A>,
    Option<Responder<R, AddActorMessage<R, A>>>,
);

pub trait AddAnyActorMessage<R: AsyncRuntime>: Any + Send {
    fn create_collector(&self) -> Box<dyn GarbageCollector<R>>;
}

/// Message adds actor to gc list.
pub struct AddActorMessage<R: AsyncRuntime, A: VirtualActor> {
    /// Actor id.
    pub id: A::Id,
    /// Actor context
    pub weak_ctx: WeakActorContext<R>,
    /// Actor registry
    pub actor_registry: VirtualActorRegistry<R>,
}

impl<R: AsyncRuntime, A: VirtualActor> Message for AddActorMessage<R, A> {
    type Result = ();

    fn name() -> v_core::message::MessageName {
        stringify!(AddActorMessage)
    }
}

impl<R: AsyncRuntime, A: VirtualActor> AddActorMessage<R, A> {
    pub(crate) fn box_any(
        self,
        responder: Option<Responder<R, Self>>,
    ) -> Box<dyn AddAnyActorMessage<R>> {
        Box::new((self, responder))
    }

    pub(crate) fn unbox_any(boxed: Box<dyn AddAnyActorMessage<R>>) -> Option<MessageTuple<R, A>> {
        let box_any: Box<dyn Any + Send> = boxed;
        let unboxed = box_any.downcast::<MessageTuple<R, A>>().ok()?;
        Some(*unboxed)
    }
}

impl<R: AsyncRuntime, A: VirtualActor> AddAnyActorMessage<R> for MessageTuple<R, A> {
    fn create_collector(&self) -> Box<dyn GarbageCollector<R>> {
        let collector = GarbageCollectorForActor::<R, A>::new(&self.0.actor_registry);
        Box::new(collector)
    }
}
