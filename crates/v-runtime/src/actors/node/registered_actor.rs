use serde::{Deserialize, Serialize};
use v_core::prelude::ActorName;

/// Registered actor information
#[derive(Serialize, Deserialize, Eq, PartialEq, Debug)]
pub struct RegisteredActor {
    /// Virtual actor name
    pub virtual_actor_name: ActorName,
    /// Local actor name
    pub local_actor_name: ActorName,
}
