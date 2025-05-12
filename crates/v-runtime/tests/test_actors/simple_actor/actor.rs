use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{Actor, ActorWithId},
    context::{ActorContext, MessageContext},
    message::MessageHandler,
    virtual_actor::{ActorName, name_literal},
};

use super::super::test_actor::{IncrementMessage, TestMessage, TestVirtualActor};

pub struct SimpleActor {
    id: u8,
}

impl SimpleActor {
    pub const fn new(id: u8) -> Self {
        Self { id }
    }
}

impl<R: AsyncRuntime> ActorWithId<R, u8> for SimpleActor {
    fn id(&self) -> &u8 {
        &self.id
    }
}

impl<R: AsyncRuntime> Actor<R> for SimpleActor {
    type VirtualActor = TestVirtualActor;

    fn name() -> ActorName {
        static ACTOR_NAME: ActorName = name_literal!(stringify!(SimpleActor));
        ACTOR_NAME.clone()
    }
}

impl<R: AsyncRuntime> MessageHandler<R, TestMessage> for SimpleActor {
    async fn handle(
        &mut self,
        message: MessageContext<R, TestMessage>,
        _: &ActorContext<R, TestVirtualActor>,
    ) -> u8 {
        message.message.value * 2
    }
}

impl<R: AsyncRuntime> MessageHandler<R, IncrementMessage> for SimpleActor {
    async fn handle(
        &mut self,
        _: MessageContext<R, IncrementMessage>,
        _: &ActorContext<R, TestVirtualActor>,
    ) -> u8 {
        self.id += 1;
        self.id
    }
}
