use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{Actor, DefaultActorFactory},
    context::ActorContext,
    message::MessageHandler,
    virtual_actor::ActorName,
};

use super::virtual_actor::DefaultVirtualActor;

#[derive(Default)]
pub struct DefaultActor;

impl<R: AsyncRuntime> Actor<R> for DefaultActor {
    type VirtualActor = DefaultVirtualActor;

    type Factory = DefaultActorFactory<R, Self>;

    fn name() -> ActorName {
        static ACTOR_NAME: ActorName = ActorName(arcstr::literal!("DefaultActor"));
        ACTOR_NAME.clone()
    }
}

impl<R: AsyncRuntime> MessageHandler<R, ()> for DefaultActor {
    async fn handle(&mut self, (): (), _: &ActorContext<R, DefaultVirtualActor>) {}
}
