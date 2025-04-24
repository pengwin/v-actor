use core::panic;
use std::sync::atomic::Ordering;

use futures_lite::FutureExt;
use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{Actor, ActorWithId},
    context::Context,
    message::{Message, MessageHandler},
    virtual_actor::{ActorName, VirtualActorAddress},
};

use super::{
    CommunicateMessage, ExternalCounterMessage, IncrementMessage, PanicMessage, SignalMessage,
    StopMessage, TestActorFactory, TestMessage, TestVirtualActor, WaitMessage,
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
    async fn handle(&mut self, message: TestMessage, _: &Context<R>) -> u8 {
        message.value * 2
    }
}

impl<R: AsyncRuntime> MessageHandler<R, PanicMessage> for TestActor {
    async fn handle(&mut self, message: PanicMessage, _: &Context<R>) {
        panic!("PanicMessage: {}", message.value);
    }
}

impl<R: AsyncRuntime> MessageHandler<R, IncrementMessage> for TestActor {
    async fn handle(&mut self, _: IncrementMessage, _: &Context<R>) -> u8 {
        self.state += 1;
        self.state
    }
}

impl<R: AsyncRuntime> MessageHandler<R, StopMessage> for TestActor {
    async fn handle(&mut self, _: StopMessage, ctx: &Context<R>) {
        ctx.graceful_shutdown();
    }
}

impl<R: AsyncRuntime> MessageHandler<R, CommunicateMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: CommunicateMessage,
        ctx: &Context<R>,
    ) -> <CommunicateMessage as Message>::Result {
        let addr = ctx.addr::<Self::VirtualActor>(self.id + 10)?;

        let new_msg = TestMessage { value: msg.value };
        let response = addr.send(new_msg).await?;

        Ok(msg.value + response)
    }
}

impl<R: AsyncRuntime> MessageHandler<R, ExternalCounterMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: ExternalCounterMessage,
        _: &Context<R>,
    ) -> <ExternalCounterMessage as Message>::Result {
        msg.counter.fetch_add(1, Ordering::AcqRel);
    }
}

impl<R: AsyncRuntime> MessageHandler<R, WaitMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: WaitMessage,
        _: &Context<R>,
    ) -> <WaitMessage as Message>::Result {
        let duration = msg.timeout;
        let timeout_fut = async {
            R::sleep(duration).await;

            panic!("Timeout after {:?}", duration);
        };
        msg.notify.notified().or(timeout_fut).await;
    }
}

impl<R: AsyncRuntime> MessageHandler<R, SignalMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: SignalMessage,
        _: &Context<R>,
    ) -> <SignalMessage as Message>::Result {
        msg.notify.notify_one();
    }
}
