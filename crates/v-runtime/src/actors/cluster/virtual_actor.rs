use v_actor_derive::VirtualActor;

use super::messages::{DescribeCluster, PeerChanged};

/// The view of the local node on its cluster; one per node, with the id `()`.
#[derive(VirtualActor)]
#[v_core]
#[message(DescribeCluster)]
#[message(PeerChanged)]
pub struct ClusterVirtualActor;
