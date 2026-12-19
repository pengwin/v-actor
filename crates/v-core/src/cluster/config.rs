use std::collections::HashSet;

use crate::{transport::TransportEndpoint, utils::name_type, virtual_actor::VirtualActor};

use super::{ClusterError, key_hash, rendezvous_score};

name_type!(NodeId);

/// A node of the cluster and the endpoint it is reached at.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ClusterNode {
    /// Id of the node, unique in the cluster.
    pub id: NodeId,
    /// Endpoint of the server transport of the node.
    pub endpoint: TransportEndpoint,
}

/// The nodes of a static cluster and which of them is this one.
#[derive(Debug, Clone)]
pub struct ClusterConfig {
    local: NodeId,
    nodes: Box<[ClusterNode]>,
}

impl ClusterConfig {
    /// Creates the configuration of the node `local` in the cluster of `nodes`.
    ///
    /// # Errors
    ///
    /// Returns an error without nodes, when two nodes have the same id, or when `local` is not
    /// one of the nodes.
    pub fn new(local: NodeId, nodes: Vec<ClusterNode>) -> Result<Self, ClusterError> {
        if nodes.is_empty() {
            return Err(ClusterError::NoNodes);
        }
        let mut seen = HashSet::with_capacity(nodes.len());
        if let Some(node) = nodes.iter().find(|node| !seen.insert(&node.id)) {
            return Err(ClusterError::DuplicateNode(node.id.clone()));
        }
        if !seen.contains(&local) {
            return Err(ClusterError::UnknownLocalNode(local));
        }
        Ok(Self {
            local,
            nodes: nodes.into_boxed_slice(),
        })
    }

    /// Id of this node.
    #[must_use]
    pub const fn local(&self) -> &NodeId {
        &self.local
    }

    /// Hash of the members of the cluster and their endpoints.
    ///
    /// It is the same on every node of one configuration, whatever the order of its list.
    /// Nodes compare it when they connect, so
    /// two nodes configured differently refuse each other instead of disagreeing on owners.
    #[must_use]
    pub fn fingerprint(&self) -> u64 {
        let mut nodes: Vec<&ClusterNode> = self.nodes.iter().collect();
        nodes.sort_unstable_by(|left, right| left.id.as_str().cmp(right.id.as_str()));
        super::hash::strings_hash(nodes.iter().flat_map(|node| {
            [
                node.id.as_str(),
                node.endpoint.name.as_str(),
                node.endpoint.endpoint.as_str(),
            ]
        }))
    }

    /// Every node of the cluster, this one included, in the order of the configuration.
    #[must_use]
    pub fn nodes(&self) -> &[ClusterNode] {
        &self.nodes
    }

    /// The node `id`, when it is in the cluster.
    #[must_use]
    pub fn node(&self, id: &NodeId) -> Option<&ClusterNode> {
        self.nodes.iter().find(|node| node.id == *id)
    }

    /// Whether `id` is this node.
    #[must_use]
    pub fn is_local(&self, id: &NodeId) -> bool {
        self.local == *id
    }

    /// The node that owns the directory entry of the key whose hash is `key`.
    #[must_use]
    pub fn owner_of_hash(&self, key: u64) -> &ClusterNode {
        let mut best = &self.nodes[0];
        let mut best_score = rendezvous_score(best.id.as_str(), key);
        for node in &self.nodes[1..] {
            let score = rendezvous_score(node.id.as_str(), key);
            // Ties are broken by the node id, so the answer does not depend on the order.
            if score > best_score || (score == best_score && node.id.as_str() > best.id.as_str()) {
                best = node;
                best_score = score;
            }
        }
        best
    }

    /// The node that owns the directory entry of the actor `id` of type `A`.
    ///
    /// # Errors
    ///
    /// Returns an error when `id` cannot be serialized.
    pub fn owner<A: VirtualActor>(&self, id: &A::Id) -> Result<&ClusterNode, ClusterError> {
        let bytes =
            serde_json::to_vec(id).map_err(|err| ClusterError::Serialization(err.to_string()))?;
        Ok(self.owner_of_hash(key_hash(A::name().as_str(), &bytes)))
    }
}
