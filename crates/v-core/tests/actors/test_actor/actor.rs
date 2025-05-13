use core::panic;
use std::sync::atomic::Ordering;

use futures_lite::FutureExt;
use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{Actor, ActorWithId},
    context::{ActorContext, MessageContext},
    message::{Message, MessageHandler},
    virtual_actor::{name_literal, ActorName}, DefaultRuntime,
};

use super::{
    CommunicateMessage, ExternalCounterMessage, GetThreadNameMessage, IncrementMessage,
    PanicMessage, SignalMessage, StopMessage, TestMessage, TestVirtualActor, WaitMessage,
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

    fn name() -> ActorName {
        static ACTOR_NAME: ActorName = name_literal!(stringify!(TestActor));
        ACTOR_NAME.clone()
    }
}

impl<R: AsyncRuntime> MessageHandler<R, TestMessage> for TestActor {
    async fn handle(
        &mut self,
        message: MessageContext<R, TestMessage>,
        _: &ActorContext<R, Self::VirtualActor>,
    ) -> u8 {
        message.message.value * 2
    }
}

impl<R: AsyncRuntime> MessageHandler<R, PanicMessage> for TestActor {
    async fn handle(
        &mut self,
        message: MessageContext<R, PanicMessage>,
        _: &ActorContext<R, Self::VirtualActor>,
    ) {
        panic!("PanicMessage: {}", message.message.value);
    }
}

impl<R: AsyncRuntime> MessageHandler<R, IncrementMessage> for TestActor {
    async fn handle(
        &mut self,
        _: MessageContext<R, IncrementMessage>,
        _: &ActorContext<R, Self::VirtualActor>,
    ) -> u8 {
        self.state += 1;
        self.state
    }
}

impl<R: AsyncRuntime> MessageHandler<R, StopMessage> for TestActor {
    async fn handle(
        &mut self,
        _: MessageContext<R, StopMessage>,
        ctx: &ActorContext<R, Self::VirtualActor>,
    ) {
        ctx.graceful_shutdown();
    }
}

impl<R: AsyncRuntime> MessageHandler<R, CommunicateMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: MessageContext<R, CommunicateMessage>,
        ctx: &ActorContext<R, Self::VirtualActor>,
    ) -> <CommunicateMessage as Message>::Result {
        let addr = ctx.local_addr::<Self::VirtualActor>(&(self.id + 10))?;

        let new_msg = TestMessage {
            value: msg.message.value,
        };
        let response = addr.send_local(new_msg.into()).await?;

        Ok(msg.message.value + response)
    }
}

impl<R: AsyncRuntime> MessageHandler<R, ExternalCounterMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: MessageContext<R, ExternalCounterMessage>,
        _: &ActorContext<R, Self::VirtualActor>,
    ) -> <ExternalCounterMessage as Message>::Result {
        msg.message.counter.fetch_add(1, Ordering::AcqRel);
    }
}

impl<R: AsyncRuntime> MessageHandler<R, WaitMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: MessageContext<R, WaitMessage>,
        _: &ActorContext<R, Self::VirtualActor>,
    ) -> <WaitMessage as Message>::Result {
        let duration = msg.message.timeout;
        let timeout_fut = async {
            DefaultRuntime::sleep(duration).await;

            panic!("Timeout after {:?}", duration);
        };
        msg.message.notify.notified().or(timeout_fut).await;
    }
}

impl<R: AsyncRuntime> MessageHandler<R, SignalMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: MessageContext<R, SignalMessage>,
        _: &ActorContext<R, Self::VirtualActor>,
    ) -> <SignalMessage as Message>::Result {
        msg.message.notify.notify_one();
    }
}

#[allow(clippy::redundant_closure_for_method_calls)]
impl<R: AsyncRuntime> MessageHandler<R, GetThreadNameMessage> for TestActor {
    async fn handle(
        &mut self,
        _: MessageContext<R, GetThreadNameMessage>,
        _: &ActorContext<R, Self::VirtualActor>,
    ) -> <GetThreadNameMessage as Message>::Result {
        std::thread::current()
            .name()
            .map_or_else(|| "Unknown".to_string(), |s| s.to_string())
    }
}
