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

impl MessageHandler< IncrementMessage> for TestActor {
    async fn handle(
        &mut self,
        _: MessageContext< IncrementMessage>,
        _: &ActorContext< Self::VirtualActor>,
    ) {
        self.state += 1;
    }
}

impl MessageHandler< AddStateMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: MessageContext< AddStateMessage>,
        _: &ActorContext< Self::VirtualActor>,
    ) -> u8 {
        self.state += msg.message.value;
        self.state
    }
}

impl MessageHandler< PanicMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: MessageContext< PanicMessage>,
        _: &ActorContext< Self::VirtualActor>,
    ) {
        panic!("Panic message received: {}", msg.message.message);
    }
}
