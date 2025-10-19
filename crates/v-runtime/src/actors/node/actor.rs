use std::sync::Arc;

use v_core::{
    context::{ActorContext, MessageContext},
    message::{Message, MessageHandler},
    transport::TransportEndpoint,
};

use v_actor_derive::Actor;

use crate::{NodeName, actors::node::messages::NodeDescription};

use super::registered_actor::RegisteredActor;
use super::{messages::DescribeSelf, virtual_actor::NodeVirtualActor};

/// Actor that handles garbage collection of virtual actors.
#[derive(Actor)]
#[v_core]
#[virtual_actor(NodeVirtualActor)]
pub struct NodeActor {
    node_name: NodeName,
    actors: Arc<[RegisteredActor]>,
    endpoints: Arc<[TransportEndpoint]>,
}

impl NodeActor {
    /// Create a new [`NodeActor`]
    #[must_use]
    pub fn new(
        node_name: NodeName,
        actors: Arc<[RegisteredActor]>,
        endpoints: Arc<[TransportEndpoint]>,
    ) -> Self {
        Self {
            node_name,
            actors,
            endpoints,
        }
    }
}

impl MessageHandler<DescribeSelf> for NodeActor {
    async fn handle(
        &mut self,
        _: MessageContext<DescribeSelf>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> <DescribeSelf as Message>::Result {
        NodeDescription {
            node_name: self.node_name.clone(),
            actors: self.actors.clone(),
            endpoints: self.endpoints.clone(),
        }
    }
}
