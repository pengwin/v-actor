use std::sync::Arc;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use v_core::{
    actor::{Actor, ActorFactory},
    transport::TransportEndpoint,
    virtual_actor::{ActorName, VirtualActor},
};

use crate::NodeName;
use crate::actors::node::NodeActorFactory;

/// Registered actor information
#[derive(Serialize, Deserialize, Eq, PartialEq, Clone, Debug)]
pub struct RegisteredActor {
    /// Virtual actor name
    pub virtual_actor_name: ActorName,
    /// Local actor name
    pub local_actor_name: ActorName,
}

/// Collection of actor names to be tracked by the `NodeActor`
#[derive(Clone)]
pub struct NodeActorFactoryBuilder {
    node_name: Arc<Mutex<Option<NodeName>>>,
    actors: Arc<Mutex<Vec<RegisteredActor>>>,
    endpoints: Arc<Mutex<Vec<TransportEndpoint>>>,
}

impl Default for NodeActorFactoryBuilder {
    fn default() -> Self {
        Self {
            node_name: Arc::new(Mutex::new(None)),
            actors: Arc::new(Mutex::new(Vec::new())),
            endpoints: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl NodeActorFactoryBuilder {
    /// Set the node name for the factory builder
    pub fn set_node_name(&self, node_name: &NodeName) {
        let mut guard = self.node_name.lock();
        *guard = Some(node_name.clone());
    }

    /// Register an actor to be exposed by the `NodeActor`
    pub fn register_actor<F>(&mut self)
    where
        F: ActorFactory,
    {
        let v_actor_name = <F::Actor as Actor>::VirtualActor::name();
        let la_actor_name = <F::Actor as Actor>::name();
        let actor = RegisteredActor {
            virtual_actor_name: v_actor_name,
            local_actor_name: la_actor_name,
        };
        let mut guard = self.actors.lock();
        guard.push(actor);
    }

    /// Register endpoint to be exposed by the [`NodeActor`]
    pub fn register_endpoint(&self, endpoint: TransportEndpoint) {
        let mut guard = self.endpoints.lock();
        guard.push(endpoint);
    }

    /// Get actors
    #[must_use]
    pub fn get_actors(&self) -> Vec<RegisteredActor> {
        self.actors.lock().clone()
    }

    /// Get endpoints
    #[must_use]
    pub fn get_endpoints(&self) -> Vec<TransportEndpoint> {
        self.endpoints.lock().clone()
    }

    /// Get node name
    #[must_use]
    pub fn get_node_name(&self) -> Option<NodeName> {
        self.node_name.lock().clone()
    }
}

impl From<NodeActorFactoryBuilder> for NodeActorFactory {
    fn from(val: NodeActorFactoryBuilder) -> Self {
        Self::new(val)
    }
}
