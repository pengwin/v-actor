use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::Actor,
    context::{ActorContext, MessageContext},
    message::MessageHandler,
    virtual_actor::{ActorName, name_literal},
};

use super::virtual_actor::DefaultVirtualActor;

#[derive(Default)]
pub struct DefaultActor;

impl<R: AsyncRuntime> Actor<R> for DefaultActor {
    type VirtualActor = DefaultVirtualActor;

    fn name() -> ActorName {
        static ACTOR_NAME: ActorName = name_literal!(stringify!(DefaultActor));
        ACTOR_NAME.clone()
    }
}

impl<R: AsyncRuntime> MessageHandler<R, ()> for DefaultActor {
    async fn handle(&mut self, _: MessageContext<R, ()>, _: &ActorContext<R, DefaultVirtualActor>) {
    }
}
