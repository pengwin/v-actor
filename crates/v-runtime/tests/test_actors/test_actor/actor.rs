use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

use tokio::sync::Notify;
use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{Actor, ActorWithId},
    context::{ActorContext, MessageContext},
    message::MessageHandler,
    virtual_actor::{ActorName, name_literal},
};

use super::{IncrementMessage, TestMessage, TestVirtualActor};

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
        _: &ActorContext< TestVirtualActor>,
    ) -> u8 {
        message.message.value * 2
    }
}

impl MessageHandler< IncrementMessage> for TestActor {
    async fn handle(
        &mut self,
        _: MessageContext< IncrementMessage>,
        _: &ActorContext< TestVirtualActor>,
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
