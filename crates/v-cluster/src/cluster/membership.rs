use std::sync::Arc;

use v_core::utils::{BoxedFuture, BoxedSendFuture};

use super::{ClusterConfig, ClusterError, ClusterNode, Lease, LeaseState, NodeId};

/// A node that takes part in the cluster, as consensus registered it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Member {
    /// The node and the endpoint it is reached at.
    pub node: ClusterNode,
    /// Which start of the process of the node this is. A node that restarts comes back as a
    /// new incarnation, so nothing it knew before the restart is trusted.
    pub incarnation: u64,
}

/// The membership of the cluster in one epoch, as consensus committed it.
///
/// Consensus decides only this: which nodes take part, and which of them vote. Every committed
/// change starts a new epoch, and epochs only grow while the cluster runs.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Membership {
    /// The epoch: grows with every committed change of the membership.
    pub epoch: u64,
    /// The nodes that vote on changes, sorted.
    pub voters: Vec<NodeId>,
    /// The nodes that follow the decisions without voting, sorted.
    pub learners: Vec<NodeId>,
    /// The nodes that registered as members, sorted by id.
    pub members: Vec<Member>,
}

impl Membership {
    /// Whether `node` registered as a member.
    #[must_use]
    pub fn is_member(&self, node: &NodeId) -> bool {
        self.members.iter().any(|member| member.node.id == *node)
    }
}

/// What the local node knows of the consensus on membership.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MembershipStatus {
    /// The node that leads the voters, as far as the local node knows.
    pub leader: Option<NodeId>,
    /// The latest membership the local node applied.
    pub membership: Membership,
    /// The lease of the local node.
    pub lease: LeaseState,
}

/// What the consensus of the local node reports to the cluster actor, which passes it on to
/// its subscribers (the directories, once they rebuild owners).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MembershipEvent {
    /// The local node applied a new membership.
    Changed(Membership),
    /// The local node lost its lease: it stopped acting as a member. It tries to rejoin as a
    /// new incarnation.
    Fenced {
        /// The incarnation that lost its lease.
        incarnation: u64,
    },
    /// The local node joined again, as the new incarnation `member`, after it was fenced.
    Rejoined(Member),
}

/// Carries consensus messages to other nodes: a transport implements it.
pub trait RaftClient: Send + Sync + 'static {
    /// Sends the encoded `request` to `node` and returns its encoded answer.
    fn raft_call<'a>(
        &'a self,
        node: &'a ClusterNode,
        request: Vec<u8>,
    ) -> BoxedSendFuture<'a, Result<Vec<u8>, ClusterError>>;
}

/// Hands consensus messages that arrive from other nodes to the local consensus.
pub trait RaftInbox: Send + Sync + 'static {
    /// Handles the encoded `request` and returns the encoded answer.
    fn deliver(&self, request: Vec<u8>) -> BoxedSendFuture<'static, Result<Vec<u8>, ClusterError>>;
}

/// Called with every [`MembershipEvent`] of the local node.
pub type MembershipListener =
    Arc<dyn Fn(MembershipEvent) -> BoxedSendFuture<'static, ()> + Send + Sync>;

/// The consensus on membership of the local node. It lives on the executor thread of the
/// cluster actor, which owns it, and need not be `Send`.
pub trait MembershipConsensus {
    /// Where the transport hands the consensus messages of other nodes.
    fn inbox(&self) -> Arc<dyn RaftInbox>;

    /// Makes the local node a member: a voter of the configuration starts the consensus
    /// with the other voters, and every node registers with the leader, as a learner unless
    /// it is a voter. From then on the node renews its lease, fences itself when it cannot,
    /// and rejoins as a new incarnation. Returns the membership that includes the node.
    fn join(&self) -> BoxedFuture<'_, Result<Membership, ClusterError>>;

    /// Removes `node` from the members and the voters, through the leader.
    fn remove(&self, node: NodeId) -> BoxedFuture<'_, Result<Membership, ClusterError>>;

    /// The leader and the latest applied membership.
    fn status(&self) -> MembershipStatus;

    /// Stops the consensus of the local node.
    fn shutdown(&self) -> BoxedFuture<'_, ()>;
}

/// Starts the [`MembershipConsensus`] of a node, on the thread of the cluster actor.
pub trait MembershipConsensusFactory: Send + Sync + 'static {
    /// Starts the consensus of the local node of `config`, which reaches other nodes through
    /// `client`, renews `lease` while the node is a member, and reports every event to
    /// `listener`.
    fn start(
        &self,
        config: Arc<ClusterConfig>,
        client: Arc<dyn RaftClient>,
        lease: Lease,
        listener: MembershipListener,
    ) -> BoxedFuture<'static, Result<Box<dyn MembershipConsensus>, ClusterError>>;
}
