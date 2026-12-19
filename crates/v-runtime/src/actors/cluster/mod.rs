//! The cluster actor: the view of the local node on its static cluster and on its peers.

mod actor;
mod factory;
mod messages;
mod virtual_actor;

pub use actor::ClusterActor;
pub use factory::ClusterActorFactory;
pub use messages::{ClusterDescription, DescribeCluster, PeerChanged};
pub use virtual_actor::ClusterVirtualActor;
