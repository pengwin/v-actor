use std::collections::BTreeMap;

use openraft::entry::RaftEntry;
use v_core::cluster::{Member, Membership, NodeId};

use crate::types::{Entry, EntryPayload, LogId, MembershipCommand, StoredMembership};

/// What the applied log says about membership.
///
/// The epoch is the index of the last entry that changed the membership: entries are applied
/// in the same order on every node, so every node gets the same epoch for the same membership,
/// and it only grows while the log does.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct MembershipState {
    /// The last applied entry.
    pub last_applied: Option<LogId>,
    /// The voters and learners, as openraft keeps them.
    pub raft_membership: StoredMembership,
    /// The registered members by node.
    pub members: BTreeMap<NodeId, Member>,
    /// Index of the last entry that changed the membership.
    pub epoch: u64,
}

impl MembershipState {
    /// Applies `entry`; returns whether the membership changed.
    pub fn apply(&mut self, entry: &Entry) -> bool {
        let log_id = entry.log_id();
        self.last_applied = Some(log_id.clone());
        let changed = match &entry.payload {
            EntryPayload::Blank => false,
            EntryPayload::Normal(MembershipCommand::Register(member)) => {
                let previous = self.members.insert(member.node.id.clone(), member.clone());
                previous.as_ref() != Some(member)
            }
            EntryPayload::Normal(MembershipCommand::Unregister(node)) => {
                self.members.remove(node).is_some()
            }
            EntryPayload::Membership(membership) => {
                self.raft_membership =
                    StoredMembership::new(Some(log_id.clone()), membership.clone());
                true
            }
        };
        if changed {
            self.epoch = log_id.index();
        }
        changed
    }

    /// The membership of the current epoch.
    pub fn membership(&self) -> Membership {
        let raft = self.raft_membership.membership();
        let mut voters: Vec<NodeId> = raft.voter_ids().collect();
        voters.sort_unstable();
        let mut learners: Vec<NodeId> = raft.non_write_voter_ids().collect();
        learners.sort_unstable();
        Membership {
            epoch: self.epoch,
            voters,
            learners,
            members: self.members.values().cloned().collect(),
        }
    }
}
