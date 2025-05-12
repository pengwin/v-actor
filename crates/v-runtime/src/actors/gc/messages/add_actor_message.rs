use std::sync::OnceLock;

use v_async_runtime::AsyncRuntime;
use v_core::{
    context::WeakContext,
    message::{Message, MessageName},
    registry::WeakVirtualActorRegistry,
    virtual_actor::VirtualActor,
};

/// Message adds actor to gc list.
pub struct AddActorMessage<R: AsyncRuntime, A: VirtualActor> {
    /// Actor id.
    pub id: A::Id,
    /// Actor context
    pub weak_ctx: WeakContext<R>,
    /// Actor registry
    pub actor_registry: WeakVirtualActorRegistry<R>,
    /// Start gc flag. Message will start garbage collection
    pub start_gc: bool,
}

impl<R: AsyncRuntime, A: VirtualActor> Message for AddActorMessage<R, A> {
    type Result = ();

    fn name() -> MessageName {
        static ACTOR_NAME: OnceLock<MessageName> = OnceLock::new();
        ACTOR_NAME
            .get_or_init(|| format!("{}<{}>", stringify!(AddActorMessage), A::name()).into())
            .clone()
    }
}
