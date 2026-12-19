use std::fmt;

use v_core::cluster::{Member, NodeId};

/// A change of the registered members, written to the Raft log by the leader.
///
/// Which nodes vote and which learn is kept by openraft itself, in membership entries of the
/// same log; these commands add what openraft does not know: the incarnation of a member.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MembershipCommand {
    /// `member` takes part in the cluster; it replaces an earlier incarnation of the node.
    Register(Member),
    /// The node no longer takes part in the cluster.
    Unregister(NodeId),
}

impl fmt::Display for MembershipCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Register(member) => write!(
                f,
                "register {} (incarnation {})",
                member.node.id, member.incarnation
            ),
            Self::Unregister(node) => write!(f, "unregister {node}"),
        }
    }
}
