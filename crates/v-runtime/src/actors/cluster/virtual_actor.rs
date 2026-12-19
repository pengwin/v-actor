use v_actor_derive::VirtualActor;

use super::messages::{
    DescribeCluster, GetMembership, GetRaftInbox, JoinCluster, LeaveCluster, MembershipApplied,
    PeerChanged, RemoveNode, SubscribeMembership,
};

/// The view of the local node on its cluster; one per node, with the id `()`.
#[derive(VirtualActor)]
#[v_core]
#[message(DescribeCluster)]
#[message(PeerChanged)]
#[message(JoinCluster)]
#[message(LeaveCluster)]
#[message(RemoveNode)]
#[message(GetMembership)]
#[message(SubscribeMembership)]
#[message(GetRaftInbox)]
#[message(MembershipApplied)]
pub struct ClusterVirtualActor;
