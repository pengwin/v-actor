use serde::{Deserialize, Serialize};
use v_actor_derive::Message;
use v_core::transport::TransportEndpoint;

use crate::NodeName;

use super::super::factory_builder::RegisteredActor;

/// Node description
#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
pub struct NodeDescription {
    /// Node name
    pub node_name: NodeName,
    /// Registered actors
    pub actors: Vec<RegisteredActor>,
    /// Endpoints
    pub endpoints: Vec<TransportEndpoint>,
}

/// Describe self message
#[derive(Message, Serialize, Deserialize)]
#[v_core]
#[result(NodeDescription)]
pub struct DescribeSelf;
