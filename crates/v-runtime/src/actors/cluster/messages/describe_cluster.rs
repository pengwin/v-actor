use serde::{Deserialize, Serialize};
use v_actor_derive::Message;
use v_core::cluster::{ClusterNode, NodeId, PeerStatus};

/// The cluster as the local node sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClusterDescription {
    /// The local node.
    pub local: NodeId,
    /// Every node of the configuration, the local one included.
    pub nodes: Vec<ClusterNode>,
    /// [`v_core::cluster::ClusterConfig::fingerprint`] of the configuration.
    pub fingerprint: u64,
    /// The last status a transport reported for each peer, in the order of the configuration.
    pub peers: Vec<PeerStatus>,
}

/// Asks for the [`ClusterDescription`].
#[derive(Message, Serialize, Deserialize)]
#[v_core]
#[result(ClusterDescription)]
pub struct DescribeCluster;
