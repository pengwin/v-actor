use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{Actor, ActorWithId},
    context::{ActorContext, MessageContext},
    message::MessageHandler,
    virtual_actor::{ActorName, name_literal},
};

use super::{CalculateMessage, RemoteVirtualActor, SetStateMessage};

pub struct RemoteActor {
    id: u8,
    state: u8,
}

impl RemoteActor {
    pub const fn new(id: u8) -> Self {
        Self { id, state: 0 }
    }
}

impl ActorWithId< u8> for RemoteActor {
    fn id(&self) -> &u8 {
        &self.id
    }
}

impl Actor for RemoteActor {
    type VirtualActor = RemoteVirtualActor;

    fn name() -> ActorName {
        static ACTOR_NAME: ActorName = name_literal!(stringify!(RemoteActor));
        ACTOR_NAME.clone()
    }
}

impl MessageHandler< CalculateMessage> for RemoteActor {
    async fn handle(
        &mut self,
        message: MessageContext< CalculateMessage>,
        _: &ActorContext< RemoteVirtualActor>,
    ) -> u8 {
        self.state *= message.message.value;
        self.state
    }
}

impl MessageHandler< SetStateMessage> for RemoteActor {
    async fn handle(
        &mut self,
        message: MessageContext< SetStateMessage>,
        _: &ActorContext< RemoteVirtualActor>,
    ) {
        self.state = message.message.value;
    }
}
