use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{Actor, ActorWithId},
    context::{ActorContext, MessageContext},
    message::{Message, MessageHandler},
    virtual_actor::{ActorAddressError, ActorName, name_literal},
};

use crate::test_actors::remote_actor::{CalculateMessage, RemoteVirtualActor};

use super::{IncrementMessage, SendRemoteMessage, TestMessage, TestVirtualActor};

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

impl MessageHandler< SendRemoteMessage> for TestActor {
    #[allow(clippy::future_not_send)]
    async fn handle(
        &mut self,
        msg: MessageContext< SendRemoteMessage>,
        ctx: &ActorContext< TestVirtualActor>,
    ) -> Result<u8, ActorAddressError> {
        let remote_addr = ctx
            .addr::<RemoteVirtualActor>(&self.id)
            .await
            .map_err(|e| {
                ActorAddressError::from_activation_err::<RemoteVirtualActor>(
                    &self.id,
                    &SendRemoteMessage::name(),
                    e,
                )
            })?;
        let result = remote_addr
            .send(
                CalculateMessage {
                    value: msg.message.value,
                }
                .into(),
            )
            .await?;
        Ok(result)
    }
}
