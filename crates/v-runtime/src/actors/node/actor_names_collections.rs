use std::sync::Arc;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use v_core::{
    actor::{Actor, ActorFactory},
    virtual_actor::{ActorName, VirtualActor},
};

use crate::actors::node::NodeActorFactory;

/// Registered actor information
#[derive(Serialize, Deserialize, Clone)]
pub struct RegisteredActor {
    /// Virtual actor name
    pub virtual_actor_name: ActorName,
    /// Local actor name
    pub local_actor_name: ActorName,
}

/// Collection of actor names to be tracked by the `NodeActor`
#[derive(Clone)]
pub struct ActorNamesCollections {
    actors: Arc<Mutex<Vec<RegisteredActor>>>,
}

impl Default for ActorNamesCollections {
    fn default() -> Self {
        Self {
            actors: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl ActorNamesCollections {
    /// Register an actor to be tracked by the `NodeActor`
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

    /// Get actors
    #[must_use]
    pub fn get_actors(&self) -> Vec<RegisteredActor> {
        self.actors.lock().clone()
    }
}

impl From<ActorNamesCollections> for NodeActorFactory {
    fn from(val: ActorNamesCollections) -> Self {
        Self::new(val)
    }
}
