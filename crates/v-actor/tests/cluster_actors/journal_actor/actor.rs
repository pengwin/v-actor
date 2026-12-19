use std::sync::Arc;

use v_actor_derive::Actor;
use v_core::{
    actor::{ActorFactory, ActorFactoryError, ActorId},
    context::{ActorContext, MessageContext},
    message::MessageHandler,
    runtime::RuntimeRef,
};

use super::{AppendMessage, Journal, JournalVirtualActor, ThreadNameMessage};

#[derive(Actor)]
#[v_core]
#[virtual_actor(JournalVirtualActor)]
pub struct JournalActor {
    id: u8,
    journal: Arc<Journal>,
    instance: usize,
}

impl Drop for JournalActor {
    fn drop(&mut self) {
        self.journal.on_dropped();
    }
}

impl MessageHandler<AppendMessage> for JournalActor {
    async fn handle(
        &mut self,
        message: MessageContext<AppendMessage>,
        _: &ActorContext<Self::VirtualActor>,
    ) {
        self.journal.append(
            message.message.sender,
            message.message.sequence,
            self.instance,
        );
    }
}

impl MessageHandler<ThreadNameMessage> for JournalActor {
    async fn handle(
        &mut self,
        _: MessageContext<ThreadNameMessage>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> String {
        std::thread::current()
            .name()
            .map_or_else(String::new, ToString::to_string)
    }
}

/// Creates journal actors that all write into one journal.
#[derive(Clone)]
pub struct JournalActorFactory {
    pub journal: Arc<Journal>,
}

impl ActorFactory for JournalActorFactory {
    type Actor = JournalActor;

    async fn create(
        &self,
        id: ActorId<Self::Actor>,
        _: &RuntimeRef,
    ) -> Result<Self::Actor, ActorFactoryError> {
        let instance = self.journal.on_constructed();
        Ok(JournalActor {
            id,
            journal: Arc::clone(&self.journal),
            instance,
        })
    }
}
