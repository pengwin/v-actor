use std::sync::Arc;

use v_actor_derive::Message;
use v_core::cluster::{
    ClusterError, Membership, MembershipListener, MembershipStatus, NodeId, RaftInbox,
};

/// Makes the local node a member of the cluster; answers with the membership that includes it.
#[derive(Message)]
#[v_core]
#[result(Result<Membership, ClusterError>)]
pub struct JoinCluster;

/// Takes the local node out of the cluster; answers with the membership without it.
#[derive(Message)]
#[v_core]
#[result(Result<Membership, ClusterError>)]
pub struct LeaveCluster;

/// Takes another node out of the cluster, for example one that stopped; answers with the
/// membership without it.
#[derive(Message)]
#[v_core]
#[result(Result<Membership, ClusterError>)]
pub struct RemoveNode(pub NodeId);

/// Asks what the local node knows of the consensus; `None` without one.
#[derive(Message)]
#[v_core]
#[result(Option<MembershipStatus>)]
pub struct GetMembership;

/// Registers a listener for every membership the local node applies; it gets the current one
/// at once.
#[derive(Message)]
#[v_core]
pub struct SubscribeMembership(pub MembershipListener);

/// Asks where the transport hands the consensus messages of other nodes; `None` without a
/// consensus.
#[derive(Message)]
#[v_core]
#[result(Option<Arc<dyn RaftInbox>>)]
pub struct GetRaftInbox;

/// The consensus applied a new membership. Sent by the consensus of the local node only.
#[derive(Message)]
#[v_core]
pub struct MembershipApplied(pub Membership);
