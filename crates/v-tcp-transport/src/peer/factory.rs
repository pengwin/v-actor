use std::sync::Arc;

use tokio::runtime::Handle;
use v_core::{
    actor::{ActorFactory, ActorFactoryError, ActorParameters},
    cluster::{ClusterConfig, ClusterError, NodeId},
    runtime::RuntimeRef,
};

use crate::handshake::Identity;

use super::actor::PeerActor;

/// Factory of the [`PeerActor`]s of the local node of a configuration.
#[derive(Clone)]
pub struct PeerActorFactory {
    config: Arc<ClusterConfig>,
    identity: Arc<Identity>,
    io: Handle,
}

impl PeerActorFactory {
    /// Creates the factory for the local node of `config`; connections run on `io`.
    #[must_use]
    pub fn new(config: Arc<ClusterConfig>, io: Handle) -> Self {
        Self {
            identity: Arc::new(Identity::new(&config)),
            config,
            io,
        }
    }
}

impl ActorFactory for PeerActorFactory {
    type Actor = PeerActor;

    async fn create(&self, id: NodeId, _: &RuntimeRef) -> Result<PeerActor, ActorFactoryError> {
        let node = self
            .config
            .node(&id)
            .filter(|_| !self.config.is_local(&id))
            .cloned()
            .ok_or_else(|| ActorFactoryError::from_error(&ClusterError::UnknownNode(id.clone())))?;
        Ok(PeerActor::new(
            node,
            Arc::clone(&self.identity),
            self.io.clone(),
        ))
    }

    fn parameters(&self) -> ActorParameters {
        ActorParameters {
            gc_period: None,
            idle_timeout: None,
            ..ActorParameters::default()
        }
    }
}
