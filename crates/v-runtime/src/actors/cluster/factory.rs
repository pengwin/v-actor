use std::sync::Arc;

use v_core::{
    actor::{ActorFactory, ActorFactoryError, ActorParameters},
    cluster::ClusterConfig,
    runtime::RuntimeRef,
};

use super::actor::ClusterActor;

/// Factory of the [`ClusterActor`] of one node.
#[derive(Clone)]
pub struct ClusterActorFactory {
    config: Arc<ClusterConfig>,
}

impl ClusterActorFactory {
    /// Creates the factory of the cluster actor of the local node of `config`.
    #[must_use]
    pub fn new(config: Arc<ClusterConfig>) -> Self {
        Self { config }
    }
}

impl ActorFactory for ClusterActorFactory {
    type Actor = ClusterActor;

    async fn create(&self, (): (), _: &RuntimeRef) -> Result<ClusterActor, ActorFactoryError> {
        Ok(ClusterActor::new(Arc::clone(&self.config)))
    }

    fn parameters(&self) -> ActorParameters {
        ActorParameters {
            gc_period: None,
            idle_timeout: None,
            ..ActorParameters::default()
        }
    }
}
