use std::sync::Arc;

use v_core::{
    actor::{ActorFactory, ActorFactoryError, ActorParameters},
    prelude::TransportEndpoint,
    runtime::RuntimeRef,
};

use crate::NodeName;

use super::actor::NodeActor;
use super::registered_actor::RegisteredActor;

/// Factory for [`NodeActor`]
#[derive(Clone)]
pub struct NodeActorFactory {
    node_name: NodeName,
    actors: Arc<[RegisteredActor]>,
    endpoints: Arc<[TransportEndpoint]>,
}

impl NodeActorFactory {
    /// Create a new [`NodeActorFactory`]
    #[must_use]
    pub fn new(
        node_name: NodeName,
        actors: Vec<RegisteredActor>,
        endpoints: Vec<TransportEndpoint>,
    ) -> Self {
        Self {
            node_name,
            actors: Arc::from(actors),
            endpoints: Arc::from(endpoints),
        }
    }
}

impl ActorFactory for NodeActorFactory {
    type Actor = NodeActor;

    async fn create(&self, (): (), _: &RuntimeRef) -> Result<NodeActor, ActorFactoryError> {
        Ok(NodeActor::new(
            self.node_name.clone(),
            self.actors.clone(),
            self.endpoints.clone(),
        ))
    }

    fn parameters(&self) -> ActorParameters {
        ActorParameters {
            mailbox_size: 1024,
            ..ActorParameters::default()
        }
        .pinned()
    }
}
