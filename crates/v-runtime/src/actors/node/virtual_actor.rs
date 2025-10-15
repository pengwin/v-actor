use v_actor_derive::VirtualActor;

use super::messages::DescribeSelf;

/// Garbage collects unused actors.
#[derive(VirtualActor)]
#[v_core]
#[remote_message(DescribeSelf)]
pub struct NodeVirtualActor;
