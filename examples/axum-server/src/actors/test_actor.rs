pub use v_actor::prelude::*;

use shared_actors::test_actor::{
    AddStateMessage, IncrementMessage, PanicMessage, TestVirtualActor,
};

#[derive(Actor)]
#[virtual_actor(TestVirtualActor)]
pub struct TestActor {
    id: u8,
    state: u8,
}

impl<R: AsyncRuntime> MessageHandler<R, IncrementMessage> for TestActor {
    async fn handle(&mut self, _: IncrementMessage, _: &ActorContext<R, Self::VirtualActor>) {
        self.state += 1;
    }
}

impl<R: AsyncRuntime> MessageHandler<R, AddStateMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: AddStateMessage,
        _: &ActorContext<R, Self::VirtualActor>,
    ) -> u8 {
        self.state += msg.value;
        self.state
    }
}

impl<R: AsyncRuntime> MessageHandler<R, PanicMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: PanicMessage,
        _: &ActorContext<R, Self::VirtualActor>,
    )  {
        panic!("Panic message received: {}", msg.message);
    }
}

#[derive(Clone)]
pub struct TestActorFactory;

impl<R: AsyncRuntime> ActorFactory<R> for TestActorFactory {
    type Actor = TestActor;

    async fn create(
        &self,
        id: ActorId<R, Self::Actor>,
        _: &Context<R>,
    ) -> Result<Self::Actor, errors::ActorFactoryError> {
        Ok(TestActor { id, state: 0 })
    }
}
