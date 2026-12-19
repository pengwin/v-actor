use v_actor::prelude::{
    Actor, ActorContext, ActorName, MessageContext, MessageHandler, VirtualActor,
    actor_name_literal,
};

use super::{Touch, Worker};

/// The worker as a type whose messages may cross nodes.
#[derive(VirtualActor)]
#[remote_message(Touch)]
#[id(u64)]
pub struct Remote;

impl Actor for Worker<Remote> {
    type VirtualActor = Remote;

    fn name() -> ActorName {
        static NAME: ActorName = actor_name_literal!("RemoteWorker");
        NAME.clone()
    }
}

impl MessageHandler<Touch> for Worker<Remote> {
    async fn handle(&mut self, _: MessageContext<Touch>, _: &ActorContext<Remote>) -> u64 {
        self.touch()
    }
}
