use v_core::{
    actor::{ActorFactory, ActorFactoryError},
    runtime::RuntimeRef,
};

use crate::NodeName;

use super::actor::NodeActor;
use super::actor_names_collections::ActorNamesCollections;

/// Factory for [`NodeActor`]
#[derive(Clone)]
pub struct NodeActorFactory {
    actors: ActorNamesCollections,
}

impl NodeActorFactory {
    /// Create a new [`NodeActorFactory`]
    #[must_use]
    pub fn new(actors: ActorNamesCollections) -> Self {
        Self { actors }
    }
}

impl ActorFactory for NodeActorFactory {
    type Actor = NodeActor;

    async fn create(&self, id: NodeName, _: &RuntimeRef) -> Result<NodeActor, ActorFactoryError> {
        Ok(NodeActor::new(id, self.actors.get_actors()))
    }
}
