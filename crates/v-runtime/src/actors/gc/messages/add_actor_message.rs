use std::sync::OnceLock;

use v_core::{
    context::WeakActorContext,
    message::{Message, MessageName},
    virtual_actor::VirtualActor,
};

/// Message adds actor to gc list.
pub struct AddActorMessage<A: VirtualActor> {
    /// Actor id.
    pub id: A::Id,
    /// Actor context
    pub weak_ctx: WeakActorContext<A>,
    /// Start gc flag. Message will start garbage collection
    pub start_gc: bool,
}

impl<A: VirtualActor> Message for AddActorMessage<A> {
    type Result = ();

    fn name() -> MessageName {
        static ACTOR_NAME: OnceLock<MessageName> = OnceLock::new();
        ACTOR_NAME
            .get_or_init(|| format!("{}<{}>", stringify!(AddActorMessage), A::name()).into())
            .clone()
    }
}
