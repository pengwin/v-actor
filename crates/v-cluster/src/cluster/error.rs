use v_core::message::MessageProcessingError;

use super::NodeId;

/// Errors of the cluster.
#[derive(Debug, thiserror::Error)]
pub enum ClusterError {
    /// The cluster has no node.
    #[error("The cluster has no nodes")]
    NoNodes,
    /// Two nodes have the same id.
    #[error("Node {0} is listed twice")]
    DuplicateNode(NodeId),
    /// The local node is not in the list of nodes.
    #[error("The local node {0} is not in the cluster")]
    UnknownLocalNode(NodeId),
    /// The voters of the configuration are not a valid quorum.
    #[error("Invalid voters: {0}")]
    InvalidVoters(String),
    /// The lease settings of the configuration leave no time to renew.
    #[error("Invalid lease: {0}")]
    InvalidLease(String),
    /// The local node lost its lease and acts no more until it rejoined.
    #[error("The node {0} is fenced: it holds no lease")]
    Fenced(NodeId),
    /// The consensus on membership refused or could not carry out a change.
    #[error("Membership change failed: {0}")]
    Membership(String),
    /// The owner asked is not the owner of the id in the epoch `epoch`, or a host answered the
    /// rebuild of that later epoch; the sender asks again once it applied it.
    #[error("Not the owner of the id in epoch {epoch}")]
    NotOwner {
        /// The later epoch.
        epoch: u64,
    },
    /// The owner rebuilds its entries for a new epoch, or has not applied the epoch of the
    /// sender; the sender asks again.
    #[error("The owner is not ready in this epoch")]
    NotReady,
    /// A node that is not in the cluster was named.
    #[error("Node {0} is not in the cluster")]
    UnknownNode(NodeId),
    /// An entry named a shard that is no node of the configuration.
    #[error("Shard {0} is no node of the cluster")]
    UnknownShard(u32),
    /// The directory has no local executor to run instances on.
    #[error("The directory has no local shards")]
    NoShards,
    /// An id or a message could not be encoded or decoded.
    #[error("Serialization failed: {0}")]
    Serialization(String),
    /// A node could not be reached.
    #[error("Transport failed: {0}")]
    Transport(String),
    /// A node refused to talk to this one, or this one to it: a different protocol version,
    /// codec or cluster configuration. Sending again does not help until one of them is
    /// redeployed.
    #[error("Node {node} is incompatible: {reason}")]
    Incompatible {
        /// The other node.
        node: NodeId,
        /// Why they cannot talk.
        reason: String,
    },
    /// Another node could not carry out a request.
    #[error("Remote node failed: {0}")]
    Remote(String),
    /// A node answered what the protocol does not allow at that point.
    #[error("Unexpected reply: {0}")]
    UnexpectedReply(String),
    /// The instance could not be started on its host.
    #[error("Activation of generation {generation} on {node} failed")]
    ActivationFailed {
        /// The host node.
        node: NodeId,
        /// Generation of the instance.
        generation: u64,
    },
    /// The message could not be delivered.
    #[error("Delivery failed: {0}")]
    Delivery(String),
    /// The actor failed to handle the message.
    #[error("Message processing failed: {0}")]
    Processing(#[from] MessageProcessingError),
}
