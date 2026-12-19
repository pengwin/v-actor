//! The cluster actor: the view of the local node on its cluster and on its peers, and the home
//! of the consensus on membership.

mod actor;
mod factory;
mod membership_handlers;
mod membership_setup;
mod messages;
mod virtual_actor;

pub use actor::ClusterActor;
pub use factory::ClusterActorFactory;
pub use membership_setup::{MembershipSetup, RaftClientFactory};
pub use messages::{
    ClusterDescription, DescribeCluster, GetMembership, GetRaftInbox, JoinCluster, LeaveCluster,
    MembershipApplied, PeerChanged, RemoveNode, SubscribeMembership,
};
pub use virtual_actor::ClusterVirtualActor;
