use std::sync::Arc;

use serde::{Deserialize, Serialize};
use v_actor_derive::Message;
use v_core::transport::TransportEndpoint;

use crate::NodeName;

use super::super::registered_actor::RegisteredActor;

/// Node description
#[derive(Debug, Serialize, Deserialize, Eq, PartialEq)]
pub struct NodeDescription {
    /// Name of the node
    pub node_name: NodeName,
    /// Registered actors
    pub actors: Arc<[RegisteredActor]>,
    /// Transport endpoints
    pub endpoints: Arc<[TransportEndpoint]>,
}

/// Describe self message
#[derive(Message, Serialize, Deserialize)]
#[v_core]
#[result(NodeDescription)]
pub struct DescribeSelf;
