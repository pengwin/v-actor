use v_core::{
    context::{ActorContext, MessageContext},
    message::MessageHandler,
};

use v_actor_derive::Actor;

use super::{CalculateMessage, RemoteVirtualActor, SetStateMessage};

#[derive(Actor)]
#[v_core]
#[virtual_actor(RemoteVirtualActor)]
pub struct RemoteActor {
    id: u8,
    state: u8,
}

impl RemoteActor {
    pub const fn new(id: u8) -> Self {
        Self { id, state: 0 }
    }
}

impl MessageHandler<CalculateMessage> for RemoteActor {
    async fn handle(
        &mut self,
        message: MessageContext<CalculateMessage>,
        _: &ActorContext<RemoteVirtualActor>,
    ) -> u8 {
        self.state *= message.message.value;
        self.state
    }
}

impl MessageHandler<SetStateMessage> for RemoteActor {
    async fn handle(
        &mut self,
        message: MessageContext<SetStateMessage>,
        _: &ActorContext<RemoteVirtualActor>,
    ) {
        self.state = message.message.value;
    }
}
