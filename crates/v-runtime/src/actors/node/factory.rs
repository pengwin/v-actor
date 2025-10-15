use v_core::{
    actor::{ActorFactory, ActorFactoryError},
    runtime::RuntimeRef,
};

#[derive(Clone, Debug, thiserror::Error)]
#[error("Node name missing: {0}")]
pub struct NodeNameMissing(String);

use super::actor::NodeActor;
use super::factory_builder::NodeActorFactoryBuilder;

/// Factory for [`NodeActor`]
#[derive(Clone)]
pub struct NodeActorFactory {
    builder: NodeActorFactoryBuilder,
}

impl NodeActorFactory {
    /// Create a new [`NodeActorFactory`]
    #[must_use]
    pub fn new(builder: NodeActorFactoryBuilder) -> Self {
        Self { builder }
    }
}

impl ActorFactory for NodeActorFactory {
    type Actor = NodeActor;

    async fn create(&self, (): (), _: &RuntimeRef) -> Result<NodeActor, ActorFactoryError> {
        let node_name = self
            .builder
            .get_node_name()
            .ok_or_else(node_name_missing_error)?;
        let actors = self.builder.get_actors();
        let endpoints = self.builder.get_endpoints();
        Ok(NodeActor::new(node_name, actors, endpoints))
    }
}

fn node_name_missing_error() -> ActorFactoryError {
    let err = NodeNameMissing("NodeName is not set for builder".to_string());
    ActorFactoryError::from_error(&err)
}
