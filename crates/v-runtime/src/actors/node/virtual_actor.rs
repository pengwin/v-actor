use v_actor_derive::VirtualActor;

use crate::NodeName;

use super::messages::GetActorsMessage;

/// Garbage collects unused actors.
#[derive(VirtualActor)]
#[v_core]
#[id(NodeName)]
#[remote_message(GetActorsMessage)]
pub struct NodeVirtualActor;
