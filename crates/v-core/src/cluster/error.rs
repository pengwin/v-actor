use super::NodeId;

/// Errors of the cluster configuration and of finding an owner.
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
    /// The id of an actor could not be serialized to find its owner.
    #[error("Actor id cannot be serialized: {0}")]
    Id(#[from] serde_json::Error),
}
