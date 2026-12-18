use v_actor::{
    directory::ShardedDirectory,
    prelude::{
        Actor, ActorContext, ActorFactory, ActorName, ActorWithId, Message, MessageContext,
        MessageHandler, RuntimeRef, VirtualActor, actor_name_literal, errors::ActorFactoryError,
    },
};

use super::{Single, Touch};

/// Asks the worker `target` `count` times, one ask after the other, from inside an actor.
/// Replies with the count of the worker after the last ask, or 0 when an ask failed.
#[derive(Message, serde::Serialize, serde::Deserialize)]
#[result(u64)]
pub struct Drive {
    pub target: u64,
    pub count: u64,
}

/// An actor that sends to workers through their directory.
#[derive(VirtualActor)]
#[message(Drive)]
#[id(u64)]
pub struct RelayType;

pub struct Relay {
    id: u64,
    workers: ShardedDirectory<Single>,
}

impl ActorWithId<u64> for Relay {
    fn id(&self) -> &u64 {
        &self.id
    }
}

impl Actor for Relay {
    type VirtualActor = RelayType;

    fn name() -> ActorName {
        static NAME: ActorName = actor_name_literal!("Relay");
        NAME.clone()
    }
}

impl MessageHandler<Drive> for Relay {
    async fn handle(&mut self, message: MessageContext<Drive>, _: &ActorContext<RelayType>) -> u64 {
        let address = self.workers.address(&message.message.target);
        let mut last = 0;
        for _ in 0..message.message.count {
            match address.ask(Touch).await {
                Ok(count) => last = count,
                Err(_) => return 0,
            }
        }
        last
    }
}

/// Creates relays that send to the workers of `workers`.
#[derive(Clone)]
pub struct RelayFactory {
    pub workers: ShardedDirectory<Single>,
}

impl ActorFactory for RelayFactory {
    type Actor = Relay;

    async fn create(&self, id: u64, _: &RuntimeRef) -> Result<Relay, ActorFactoryError> {
        Ok(Relay {
            id,
            workers: self.workers.clone(),
        })
    }
}
