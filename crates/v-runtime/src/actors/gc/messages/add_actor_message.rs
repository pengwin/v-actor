use v_async_runtime::AsyncRuntime;
use v_core::{context::WeakActorContext, message::Message, virtual_actor::VirtualActor};

/// Message adds actor to gc list.
pub struct AddActorMessage<R: AsyncRuntime, A: VirtualActor> {
    /// Actor id.
    pub id: A::Id,
    /// Actor context
    pub weak_ctx: WeakActorContext<R>,
}

impl<R: AsyncRuntime, A: VirtualActor> Message for AddActorMessage<R, A> {
    type Result = ();

    fn name() -> v_core::message::MessageName {
        stringify!(AddActorMessage)
    }
}
