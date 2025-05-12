pub use v_actor::prelude::*;

use shared_actors::test_actor::{
    AddStateMessage, IncrementMessage, PanicMessage, TestVirtualActor,
};

#[derive(Actor)]
#[virtual_actor(TestVirtualActor)]
pub struct TestActor {
    id: String,
    state: u8,
}

impl TestActor {
    pub const fn new(id: String) -> Self {
        Self { id, state: 0 }
    }
}

impl<R: AsyncRuntime> MessageHandler<R, IncrementMessage> for TestActor {
    async fn handle(
        &mut self,
        _: MessageContext<R, IncrementMessage>,
        _: &ActorContext<R, Self::VirtualActor>,
    ) {
        self.state += 1;
    }
}

impl<R: AsyncRuntime> MessageHandler<R, AddStateMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: MessageContext<R, AddStateMessage>,
        _: &ActorContext<R, Self::VirtualActor>,
    ) -> u8 {
        self.state += msg.message.value;
        self.state
    }
}

impl<R: AsyncRuntime> MessageHandler<R, PanicMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: MessageContext<R, PanicMessage>,
        _: &ActorContext<R, Self::VirtualActor>,
    ) {
        panic!("Panic message received: {}", msg.message.message);
    }
}
