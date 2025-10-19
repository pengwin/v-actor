use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

use tokio::sync::Notify;

use v_core::{
    context::{ActorContext, MessageContext},
    message::MessageHandler,
};

use v_actor_derive::Actor;

use super::{IncrementMessage, TestMessage, TestVirtualActor};

#[derive(Actor)]
#[v_core]
#[virtual_actor(TestVirtualActor)]
pub struct TestActor {
    id: u8,
    state: u8,
    drop_counter: Arc<AtomicU8>,
    drop_notify: Arc<Notify>,
}

impl TestActor {
    pub const fn new(id: u8, drop_counter: Arc<AtomicU8>, drop_notify: Arc<Notify>) -> Self {
        Self {
            id,
            state: 0,
            drop_counter,
            drop_notify,
        }
    }
}

impl MessageHandler<TestMessage> for TestActor {
    async fn handle(
        &mut self,
        message: MessageContext<TestMessage>,
        _: &ActorContext<TestVirtualActor>,
    ) -> u8 {
        message.message.value * 2
    }
}

impl MessageHandler<IncrementMessage> for TestActor {
    async fn handle(
        &mut self,
        _: MessageContext<IncrementMessage>,
        _: &ActorContext<TestVirtualActor>,
    ) -> u8 {
        self.state += 1;
        self.state
    }
}

impl Drop for TestActor {
    fn drop(&mut self) {
        self.drop_counter.fetch_add(1, Ordering::Relaxed);
        self.drop_notify.notify_one();
    }
}
