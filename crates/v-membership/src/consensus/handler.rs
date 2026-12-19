use std::{collections::BTreeSet, rc::Rc, sync::Arc};

use openraft::{
    async_runtime::WatchReceiver,
    errors::{ClientWriteError, RaftError},
    impls::ChangeMembers,
};
use v_core::cluster::{ClusterConfig, ClusterError, Member, Membership, NodeId};

use crate::{
    network::{AppendReply, ChangeError, RaftRequest, RaftResponse},
    state_machine::MembershipStateMachine,
    types::{MembershipCommand, MembershipTypes, Raft, Snapshot, SnapshotData},
};

/// Answers the Raft messages of other nodes, and carries out membership changes when the local
/// node leads.
pub struct RequestHandler {
    raft: Raft,
    config: Arc<ClusterConfig>,
    machine: Rc<MembershipStateMachine>,
}

fn change_error(
    err: &RaftError<MembershipTypes, ClientWriteError<MembershipTypes>>,
) -> ChangeError {
    err.forward_to_leader().map_or_else(
        || ChangeError::Failed(err.to_string()),
        |forward| ChangeError::NotLeader {
            leader: forward.leader_id.clone(),
        },
    )
}

impl RequestHandler {
    pub const fn new(
        raft: Raft,
        config: Arc<ClusterConfig>,
        machine: Rc<MembershipStateMachine>,
    ) -> Self {
        Self {
            raft,
            config,
            machine,
        }
    }

    /// Answers the encoded `request`.
    pub async fn handle(&self, request: &[u8]) -> Result<Vec<u8>, ClusterError> {
        let response = match RaftRequest::decode(request)? {
            RaftRequest::Append(request) => RaftResponse::Append(
                self.raft
                    .append_entries(request)
                    .await
                    .map(AppendReply::from)
                    .map_err(|err| err.to_string()),
            ),
            RaftRequest::Vote(request) => {
                RaftResponse::Vote(self.raft.vote(request).await.map_err(|err| err.to_string()))
            }
            RaftRequest::PreVote(request) => RaftResponse::Vote(
                self.raft
                    .pre_vote(request)
                    .await
                    .map_err(|err| err.to_string()),
            ),
            RaftRequest::Snapshot { vote, meta, data } => RaftResponse::Snapshot(
                self.raft
                    .install_full_snapshot(
                        vote,
                        Snapshot {
                            meta,
                            snapshot: SnapshotData::new(data),
                        },
                    )
                    .await
                    .map_err(|err| err.to_string()),
            ),
            change @ (RaftRequest::Join(_) | RaftRequest::Remove(_)) => {
                RaftResponse::Change(self.change(&change).await)
            }
        };
        response.encode()
    }

    /// Carries out a [`RaftRequest::Join`] or [`RaftRequest::Remove`] if the local node leads.
    pub async fn change(&self, request: &RaftRequest) -> Result<Membership, ChangeError> {
        let leader = self.raft.metrics().borrow_watched().current_leader.clone();
        if leader.as_ref() != Some(self.config.local()) {
            return Err(ChangeError::NotLeader { leader });
        }
        match request {
            RaftRequest::Join(member) => self.join(member.clone()).await,
            RaftRequest::Remove(node) => self.remove(node.clone()).await,
            other => Err(ChangeError::Failed(format!(
                "{other:?} is no membership change"
            ))),
        }
    }

    /// Adds `member` as a learner, makes it a voter if the configuration says so, and
    /// registers its incarnation.
    async fn join(&self, member: Member) -> Result<Membership, ChangeError> {
        let id = member.node.id.clone();
        let (known, voter) = {
            let metrics = self.raft.metrics().borrow_watched().clone();
            let raft_membership = metrics.membership_config.membership();
            (
                raft_membership.get_node(&id).is_some(),
                raft_membership.voter_ids().any(|voter| voter == id),
            )
        };
        if !known {
            self.raft
                .add_learner(id.clone(), member.node.clone(), true)
                .await
                .map_err(|err| change_error(&err))?;
        }
        if self.config.is_voter(&id) && !voter {
            self.raft
                .change_membership(ChangeMembers::AddVoterIds(BTreeSet::from([id])), false)
                .await
                .map_err(|err| change_error(&err))?;
        }
        self.raft
            .client_write(MembershipCommand::Register(member))
            .await
            .map_err(|err| change_error(&err))?;
        Ok(self.machine.membership())
    }

    /// Unregisters `node` and takes it out of the voters and learners.
    async fn remove(&self, node: NodeId) -> Result<Membership, ChangeError> {
        self.raft
            .client_write(MembershipCommand::Unregister(node.clone()))
            .await
            .map_err(|err| change_error(&err))?;
        let (known, voter) = {
            let metrics = self.raft.metrics().borrow_watched().clone();
            let raft_membership = metrics.membership_config.membership();
            (
                raft_membership.get_node(&node).is_some(),
                raft_membership.voter_ids().any(|voter| voter == node),
            )
        };
        let removed = BTreeSet::from([node]);
        if voter {
            self.raft
                .change_membership(ChangeMembers::RemoveVoters(removed), false)
                .await
                .map_err(|err| change_error(&err))?;
        } else if known {
            self.raft
                .change_membership(ChangeMembers::RemoveNodes(removed), false)
                .await
                .map_err(|err| change_error(&err))?;
        }
        Ok(self.machine.membership())
    }
}
