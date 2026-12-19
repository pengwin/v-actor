use std::collections::HashSet;

use v_core::{transport::TransportEndpoint, utils::name_type, virtual_actor::VirtualActor};

use super::{ClusterError, LeaseSettings, key_hash, rendezvous_score};

name_type!(NodeId);

/// A node of the cluster and the endpoint it is reached at.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ClusterNode {
    /// Id of the node, unique in the cluster.
    pub id: NodeId,
    /// Endpoint of the server transport of the node.
    pub endpoint: TransportEndpoint,
}

/// How many nodes vote on membership when the configuration does not name them.
pub const DEFAULT_VOTERS: usize = 3;

/// The most nodes that may vote on membership: more voters make every change slower and
/// survive no more failures than a cluster needs.
pub const MAX_VOTERS: usize = 7;

/// The nodes a cluster may consist of, which of them vote on its membership, how long their
/// leases last, and which of them is this one.
///
/// Every node a cluster may ever have is listed with its endpoint; which of them are members
/// at a time is decided by consensus among the voters (see [`super::Membership`]).
#[derive(Debug, Clone)]
pub struct ClusterConfig {
    local: NodeId,
    nodes: Box<[ClusterNode]>,
    voters: Box<[NodeId]>,
    lease: LeaseSettings,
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
        let mut voters: Vec<NodeId> = nodes.iter().map(|node| node.id.clone()).collect();
        voters.sort_unstable();
        voters.truncate(DEFAULT_VOTERS);
        Ok(Self {
            local,
            nodes: nodes.into_boxed_slice(),
            voters: voters.into_boxed_slice(),
            lease: LeaseSettings::DEFAULT,
        })
    }

    /// The configuration with `voters` as the nodes that vote on membership; by default they
    /// are the first [`DEFAULT_VOTERS`] node ids in sorted order. Every other node joins as a
    /// learner, which follows the decisions without voting.
    ///
    /// # Errors
    ///
    /// Returns an error without voters, with more than [`MAX_VOTERS`], with a voter listed
    /// twice or with a voter that is no node of the configuration.
    pub fn with_voters(mut self, voters: Vec<NodeId>) -> Result<Self, ClusterError> {
        if voters.is_empty() || voters.len() > MAX_VOTERS {
            return Err(ClusterError::InvalidVoters(format!(
                "{} voters, expected 1 to {MAX_VOTERS}",
                voters.len()
            )));
        }
        let mut sorted = voters;
        sorted.sort_unstable();
        if let Some(twice) = sorted.windows(2).find_map(|pair| match pair {
            [first, second] if first == second => Some(first),
            _ => None,
        }) {
            return Err(ClusterError::InvalidVoters(format!(
                "{twice} is listed twice"
            )));
        }
        if let Some(unknown) = sorted.iter().find(|id| self.node(id).is_none()) {
            return Err(ClusterError::InvalidVoters(format!(
                "{unknown} is no node of the cluster"
            )));
        }
        self.voters = sorted.into_boxed_slice();
        Ok(self)
    }

    /// The configuration with the leases of `lease`; by default [`LeaseSettings::DEFAULT`].
    #[must_use]
    pub const fn with_lease(mut self, lease: LeaseSettings) -> Self {
        self.lease = lease;
        self
    }

    /// The settings of the leases of the nodes.
    #[must_use]
    pub const fn lease(&self) -> &LeaseSettings {
        &self.lease
    }

    /// The nodes that vote on membership, in sorted order.
    #[must_use]
    pub fn voters(&self) -> &[NodeId] {
        &self.voters
    }

    /// Whether `id` votes on membership.
    #[must_use]
    pub fn is_voter(&self, id: &NodeId) -> bool {
        self.voters.contains(id)
    }

    /// Id of this node.
    #[must_use]
    pub const fn local(&self) -> &NodeId {
        &self.local
    }

    /// Hash of the nodes of the cluster, their endpoints, the voters and the lease settings.
    ///
    /// It is the same on every node of one configuration, whatever the order of its list.
    /// Nodes compare it when they connect, so two nodes configured differently refuse each
    /// other instead of disagreeing on owners or on who votes.
    #[must_use]
    pub fn fingerprint(&self) -> u64 {
        let mut nodes: Vec<&ClusterNode> = self.nodes.iter().collect();
        nodes.sort_unstable_by(|left, right| left.id.as_str().cmp(right.id.as_str()));
        let members = nodes.iter().flat_map(|node| {
            [
                node.id.as_str(),
                node.endpoint.name.as_str(),
                node.endpoint.endpoint.as_str(),
            ]
        });
        let voters = std::iter::once("voters").chain(self.voters.iter().map(NodeId::as_str));
        let lease = format!(
            "lease {} {} {}",
            self.lease.duration().as_micros(),
            self.lease.drift().as_micros(),
            self.lease.renew_interval().as_micros()
        );
        super::hash::strings_hash(members.chain(voters).chain(std::iter::once(lease.as_str())))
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
