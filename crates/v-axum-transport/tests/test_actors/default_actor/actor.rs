use v_core::{
    context::{ActorContext, MessageContext},
    message::MessageHandler,
};

use v_actor_derive::Actor;

use super::virtual_actor::DefaultVirtualActor;

#[derive(Actor, Default)]
#[virtual_actor(DefaultVirtualActor)]
#[v_core]
pub struct DefaultActor;

impl MessageHandler<()> for DefaultActor {
    async fn handle(&mut self, _: MessageContext<()>, _: &ActorContext<DefaultVirtualActor>) {}
}
