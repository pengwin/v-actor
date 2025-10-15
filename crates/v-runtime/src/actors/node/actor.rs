use v_core::{
    context::{ActorContext, MessageContext},
    message::{Message, MessageHandler},
};

use v_actor_derive::Actor;

use crate::NodeName;

use super::actor_names_collections::RegisteredActor;
use super::{messages::GetActorsMessage, virtual_actor::NodeVirtualActor};

/// Actor that handles garbage collection of virtual actors.
#[derive(Actor)]
#[v_core]
#[virtual_actor(NodeVirtualActor)]
pub struct NodeActor {
    id: NodeName,
    actors: Vec<RegisteredActor>,
}

impl NodeActor {
    /// Create a new [`NodeActor`]
    #[must_use]
    pub fn new(id: NodeName, actors: Vec<RegisteredActor>) -> Self {
        Self { id, actors }
    }
}

impl MessageHandler<GetActorsMessage> for NodeActor {
    async fn handle(
        &mut self,
        _: MessageContext<GetActorsMessage>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> <GetActorsMessage as Message>::Result {
        self.actors.clone()
    }
}
