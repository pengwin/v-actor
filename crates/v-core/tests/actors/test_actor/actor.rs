use core::panic;

use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{Actor, ActorWithId},
    context::ActorContext,
    message::{Message, MessageHandler},
    virtual_actor::ActorName,
};

use super::{
    CommunicateMessage, IncrementMessage, PanicMessage, StopMessage, TestActorFactory, TestMessage,
    TestVirtualActor,
};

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

    type Factory = TestActorFactory;

    fn name() -> ActorName {
        stringify!(TestActor)
    }
}

impl<R: AsyncRuntime> MessageHandler<R, TestMessage> for TestActor {
    async fn handle(&mut self, message: TestMessage, _: &ActorContext<R>) -> u8 {
        message.value * 2
    }
}

impl<R: AsyncRuntime> MessageHandler<R, PanicMessage> for TestActor {
    async fn handle(&mut self, message: PanicMessage, _: &ActorContext<R>) {
        panic!("PanicMessage: {}", message.value);
    }
}

impl<R: AsyncRuntime> MessageHandler<R, IncrementMessage> for TestActor {
    async fn handle(&mut self, _: IncrementMessage, _: &ActorContext<R>) -> u8 {
        self.state += 1;
        self.state
    }
}

impl<R: AsyncRuntime> MessageHandler<R, StopMessage> for TestActor {
    async fn handle(&mut self, _: StopMessage, ctx: &ActorContext<R>) {
        ctx.stop();
    }
}

impl<R: AsyncRuntime> MessageHandler<R, CommunicateMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: CommunicateMessage,
        ctx: &ActorContext<R>,
    ) -> <CommunicateMessage as Message>::Result {
        let addr = ctx.addr::<Self::VirtualActor>(self.id + 10, ctx.runtime_context())?;

        let new_msg = TestMessage { value: msg.value };
        let response = addr.send(new_msg).await?;

        Ok(msg.value + response)
    }
}
