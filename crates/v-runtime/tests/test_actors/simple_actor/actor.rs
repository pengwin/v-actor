use v_core::{
    context::{ActorContext, MessageContext},
    message::MessageHandler,
};

use v_actor_derive::Actor;

use super::super::test_actor::{IncrementMessage, TestMessage, TestVirtualActor};

#[derive(Actor)]
#[v_core]
#[virtual_actor(TestVirtualActor)]
pub struct SimpleActor {
    id: u8,
}

impl SimpleActor {
    pub const fn new(id: u8) -> Self {
        Self { id }
    }
}

impl MessageHandler<TestMessage> for SimpleActor {
    async fn handle(
        &mut self,
        message: MessageContext<TestMessage>,
        _: &ActorContext<TestVirtualActor>,
    ) -> u8 {
        message.message.value * 2
    }
}

impl MessageHandler<IncrementMessage> for SimpleActor {
    async fn handle(
        &mut self,
        _: MessageContext<IncrementMessage>,
        _: &ActorContext<TestVirtualActor>,
    ) -> u8 {
        self.id += 1;
        self.id
    }
}
