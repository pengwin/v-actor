use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{Actor, ActorWithId},
    context::ActorContext,
    message::MessageHandler,
    virtual_actor::ActorName,
};

use super::{IncrementMessage, TestMessage, TestVirtualActor};

pub struct TestActor {
    id: u8,
    state: u8,
}

impl TestActor {
    pub const fn new(id: u8) -> Self {
        Self { id, state: 0 }
    }
}

impl<R: AsyncRuntime> ActorWithId<R, u8> for TestActor {
    fn id(&self) -> &u8 {
        &self.id
    }
}

impl<R: AsyncRuntime> Actor<R> for TestActor {
    type VirtualActor = TestVirtualActor;

    fn name() -> ActorName {
        static ACTOR_NAME: ActorName = ActorName(arcstr::literal!("TestActor"));
        ACTOR_NAME.clone()
    }
}

impl<R: AsyncRuntime> MessageHandler<R, TestMessage> for TestActor {
    async fn handle(&mut self, message: TestMessage, _: &ActorContext<R, TestVirtualActor>) -> u8 {
        message.value * 2
    }
}

impl<R: AsyncRuntime> MessageHandler<R, IncrementMessage> for TestActor {
    async fn handle(&mut self, _: IncrementMessage, _: &ActorContext<R, TestVirtualActor>) -> u8 {
        self.state += 1;
        self.state
    }
}
