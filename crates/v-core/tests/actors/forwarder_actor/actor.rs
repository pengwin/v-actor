use v_actor_derive::Actor;
use v_core::{
    actor::{ActorFactory, ActorFactoryError, ActorId},
    context::{ActorContext, MessageContext},
    directory::ShardedDirectory,
    message::MessageHandler,
    runtime::RuntimeRef,
};

use crate::actors::journal_actor::{AppendMessage, JournalVirtualActor};

use super::{ForwardMessage, ForwarderVirtualActor};

#[derive(Actor)]
#[v_core]
#[virtual_actor(ForwarderVirtualActor)]
pub struct ForwarderActor {
    id: u8,
    journals: ShardedDirectory<JournalVirtualActor>,
}

impl MessageHandler<ForwardMessage> for ForwarderActor {
    async fn handle(
        &mut self,
        message: MessageContext<ForwardMessage>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> bool {
        let ForwardMessage {
            journal,
            sender,
            sequence,
        } = message.message;
        self.journals
            .address(&journal)
            .tell(AppendMessage { sender, sequence })
            .await
            .is_ok()
    }
}

/// Creates forwarders that write into the journals of `journals`.
#[derive(Clone)]
pub struct ForwarderActorFactory {
    pub journals: ShardedDirectory<JournalVirtualActor>,
}

impl ActorFactory for ForwarderActorFactory {
    type Actor = ForwarderActor;

    async fn create(
        &self,
        id: ActorId<Self::Actor>,
        _: &RuntimeRef,
    ) -> Result<Self::Actor, ActorFactoryError> {
        Ok(ForwarderActor {
            id,
            journals: self.journals.clone(),
        })
    }
}
