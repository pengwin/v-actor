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

/// Trait for message that adds actor to garbage collector.
pub trait AddAnyActorMessage<R: AsyncRuntime>: Any + Send {
    /// Create garbage collector for actor.
    /// Used to initialize garbage collector for actor.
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
    /// Start gc flag. Message will start garbage collection
    pub start_gc: bool,
}

impl<R: AsyncRuntime, A: VirtualActor> Message for AddActorMessage<R, A> {
    type Result = ();

    fn name() -> v_core::message::MessageName {
        stringify!(AddActorMessage)
    }
}

impl<R: AsyncRuntime, A: VirtualActor> AddActorMessage<R, A> {
    /// Create boxed message to abstract from particular actor
    pub fn box_any(self, responder: Option<Responder<R, Self>>) -> Box<dyn AddAnyActorMessage<R>> {
        Box::new((self, responder))
    }

    /// Attempts to unbox message from boxed one.
    #[must_use]
    pub fn unbox_any(boxed: Box<dyn AddAnyActorMessage<R>>) -> Option<MessageTuple<R, A>> {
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
