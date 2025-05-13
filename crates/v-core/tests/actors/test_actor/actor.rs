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

impl ActorWithId< u8> for TestActor {
    fn id(&self) -> &u8 {
        &self.id
    }
}

impl Actor for TestActor {
    type VirtualActor = TestVirtualActor;

    fn name() -> ActorName {
        static ACTOR_NAME: ActorName = name_literal!(stringify!(TestActor));
        ACTOR_NAME.clone()
    }
}

impl MessageHandler< TestMessage> for TestActor {
    async fn handle(
        &mut self,
        message: MessageContext< TestMessage>,
        _: &ActorContext< Self::VirtualActor>,
    ) -> u8 {
        message.message.value * 2
    }
}

impl MessageHandler< PanicMessage> for TestActor {
    async fn handle(
        &mut self,
        message: MessageContext< PanicMessage>,
        _: &ActorContext< Self::VirtualActor>,
    ) {
        panic!("PanicMessage: {}", message.message.value);
    }
}

impl MessageHandler< IncrementMessage> for TestActor {
    async fn handle(
        &mut self,
        _: MessageContext< IncrementMessage>,
        _: &ActorContext< Self::VirtualActor>,
    ) -> u8 {
        self.state += 1;
        self.state
    }
}

impl MessageHandler< StopMessage> for TestActor {
    async fn handle(
        &mut self,
        _: MessageContext< StopMessage>,
        ctx: &ActorContext< Self::VirtualActor>,
    ) {
        ctx.graceful_shutdown();
    }
}

impl MessageHandler< CommunicateMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: MessageContext< CommunicateMessage>,
        ctx: &ActorContext< Self::VirtualActor>,
    ) -> <CommunicateMessage as Message>::Result {
        let addr = ctx.local_addr::<Self::VirtualActor>(&(self.id + 10))?;

        let new_msg = TestMessage {
            value: msg.message.value,
        };
        let response = addr.send_local(new_msg.into()).await?;

        Ok(msg.message.value + response)
    }
}

impl MessageHandler< ExternalCounterMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: MessageContext< ExternalCounterMessage>,
        _: &ActorContext< Self::VirtualActor>,
    ) -> <ExternalCounterMessage as Message>::Result {
        msg.message.counter.fetch_add(1, Ordering::AcqRel);
    }
}

impl MessageHandler< WaitMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: MessageContext< WaitMessage>,
        _: &ActorContext< Self::VirtualActor>,
    ) -> <WaitMessage as Message>::Result {
        let duration = msg.message.timeout;
        let timeout_fut = async {
            DefaultRuntime::sleep(duration).await;

            panic!("Timeout after {:?}", duration);
        };
        msg.message.notify.notified().or(timeout_fut).await;
    }
}

impl MessageHandler< SignalMessage> for TestActor {
    async fn handle(
        &mut self,
        msg: MessageContext< SignalMessage>,
        _: &ActorContext< Self::VirtualActor>,
    ) -> <SignalMessage as Message>::Result {
        msg.message.notify.notify_one();
    }
}

#[allow(clippy::redundant_closure_for_method_calls)]
impl MessageHandler< GetThreadNameMessage> for TestActor {
    async fn handle(
        &mut self,
        _: MessageContext< GetThreadNameMessage>,
        _: &ActorContext< Self::VirtualActor>,
    ) -> <GetThreadNameMessage as Message>::Result {
        std::thread::current()
            .name()
            .map_or_else(|| "Unknown".to_string(), |s| s.to_string())
    }
}
