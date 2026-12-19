use std::sync::Arc;

use v_actor_derive::Message;
use v_core::cluster::{
    ClusterError, Membership, MembershipEvent, MembershipListener, MembershipStatus, NodeId,
    RaftInbox,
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

/// Registers a listener for every [`MembershipEvent`] of the local node: a new membership
/// (`MembershipChanged`), the node fencing itself, and the node rejoining. It gets the current
/// membership at once.
#[derive(Message)]
#[v_core]
pub struct SubscribeMembership(pub MembershipListener);

/// Asks where the transport hands the consensus messages of other nodes; `None` without a
/// consensus.
#[derive(Message)]
#[v_core]
#[result(Option<Arc<dyn RaftInbox>>)]
pub struct GetRaftInbox;

/// An event of the consensus of the local node. Sent by that consensus only.
#[derive(Message)]
#[v_core]
pub struct MembershipNotice(pub MembershipEvent);
