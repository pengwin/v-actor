use std::{cell::RefCell, collections::BTreeSet, rc::Rc, sync::Arc, time::Instant};

use openraft::{ReadPolicy, async_runtime::WatchReceiver, errors::RaftError, impls::ChangeMembers};
use v_core::cluster::{ClusterConfig, ClusterError, Member, Membership, NodeId};

use crate::{
    lease::LeaderLeases,
    network::{AppendReply, ChangeError, RaftRequest, RaftResponse},
    state_machine::MembershipStateMachine,
    types::{MembershipCommand, MembershipTypes, Raft, Snapshot, SnapshotData},
};

/// Answers the Raft messages of other nodes, and carries out membership changes, renews leases
/// and removes members whose lease expired when the local node leads.
pub struct RequestHandler {
    raft: Raft,
    config: Arc<ClusterConfig>,
    machine: Rc<MembershipStateMachine>,
    leases: RefCell<LeaderLeases>,
}

fn change_error<E>(err: &RaftError<MembershipTypes, E>) -> ChangeError
where
    E: openraft::TryAsRef<openraft::errors::ForwardToLeader<MembershipTypes>> + std::error::Error,
{
    err.forward_to_leader().map_or_else(
        || ChangeError::Failed(err.to_string()),
        |forward| ChangeError::NotLeader {
            leader: forward.leader_id.clone(),
        },
    )
}

/// What Raft says about a node: whether it knows it, and whether it votes.
struct RaftRole {
    known: bool,
    voter: bool,
}

impl RequestHandler {
    pub fn new(
        raft: Raft,
        config: Arc<ClusterConfig>,
        machine: Rc<MembershipStateMachine>,
    ) -> Self {
        let leases = RefCell::new(LeaderLeases::new(*config.lease()));
        Self {
            raft,
            config,
            machine,
            leases,
        }
    }

    /// Answers the encoded `request`.
    pub async fn handle(&self, request: &[u8]) -> Result<Vec<u8>, ClusterError> {
        self.respond(RaftRequest::decode(request)?).await.encode()
    }

    /// Answers `request`.
    pub async fn respond(&self, request: RaftRequest) -> RaftResponse {
        match request {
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
            RaftRequest::Join(member) => RaftResponse::Change(self.join(member).await),
            RaftRequest::Remove(node) => RaftResponse::Change(self.remove(node).await),
            RaftRequest::Renew(member) => RaftResponse::Renew(self.renew(&member).await),
        }
    }

    /// The term in which the local node leads, or who leads instead.
    fn leading(&self) -> Result<u64, ChangeError> {
        let metrics = self.raft.metrics().borrow_watched().clone();
        if metrics.current_leader.as_ref() == Some(self.config.local()) {
            Ok(metrics.current_term)
        } else {
            Err(ChangeError::NotLeader {
                leader: metrics.current_leader,
            })
        }
    }

    fn role(&self, node: &NodeId) -> RaftRole {
        let metrics = self.raft.metrics().borrow_watched().clone();
        let membership = metrics.membership_config.membership();
        RaftRole {
            known: membership.get_node(node).is_some(),
            voter: membership.voter_ids().any(|voter| voter == *node),
        }
    }

    /// Records that `node` renewed at `now`, in the current term of the local node.
    fn renewed(&self, term: u64, node: NodeId, now: Instant) {
        let mut leases = self.leases.borrow_mut();
        leases.lead(term, now);
        leases.renewed(node, now);
    }

    /// Adds `member` as a learner, makes it a voter if the configuration says so, and
    /// registers its incarnation; its lease starts.
    async fn join(&self, member: Member) -> Result<Membership, ChangeError> {
        let term = self.leading()?;
        let id = member.node.id.clone();
        let role = self.role(&id);
        if !role.known {
            self.raft
                .add_learner(id.clone(), member.node.clone(), true)
                .await
                .map_err(|err| change_error(&err))?;
        }
        if self.config.is_voter(&id) && !role.voter {
            self.raft
                .change_membership(
                    ChangeMembers::AddVoterIds(BTreeSet::from([id.clone()])),
                    false,
                )
                .await
                .map_err(|err| change_error(&err))?;
        }
        self.raft
            .client_write(MembershipCommand::Register(member))
            .await
            .map_err(|err| change_error(&err))?;
        self.renewed(term, id, Instant::now());
        Ok(self.machine.membership())
    }

    /// Unregisters `node` and takes it out of the voters and learners.
    async fn remove(&self, node: NodeId) -> Result<Membership, ChangeError> {
        self.leading()?;
        self.unregister(&node, true).await
    }

    /// Unregisters `node`, takes it out of the learners, and out of the voters when
    /// `voter_too`.
    async fn unregister(&self, node: &NodeId, voter_too: bool) -> Result<Membership, ChangeError> {
        self.raft
            .client_write(MembershipCommand::Unregister(node.clone()))
            .await
            .map_err(|err| change_error(&err))?;
        self.leases.borrow_mut().forget(node);
        let role = self.role(node);
        let removed = BTreeSet::from([node.clone()]);
        let change = if role.voter {
            voter_too.then_some(ChangeMembers::RemoveVoters(removed))
        } else {
            role.known.then_some(ChangeMembers::RemoveNodes(removed))
        };
        if let Some(change) = change {
            self.raft
                .change_membership(change, false)
                .await
                .map_err(|err| change_error(&err))?;
        }
        Ok(self.machine.membership())
    }

    /// Renews the lease of `member`, once the local node confirmed with a quorum that it still
    /// leads, so that a deposed leader grants no lease its successor does not wait for.
    async fn renew(&self, member: &Member) -> Result<(), ChangeError> {
        let term = self.leading()?;
        self.raft
            .ensure_linearizable(ReadPolicy::ReadIndex)
            .await
            .map_err(|err| change_error(&err))?;
        let registered = self
            .machine
            .membership()
            .members
            .iter()
            .any(|known| known == member);
        if !registered {
            return Err(ChangeError::NotMember);
        }
        self.renewed(term, member.node.id.clone(), Instant::now());
        Ok(())
    }

    /// The failure detector: on the leader, unregisters every member whose lease and drift
    /// passed. Voters stay voters, so the quorum keeps its size; learners leave Raft.
    pub async fn detect(&self) {
        let Ok(term) = self.leading() else {
            self.leases.borrow_mut().follow();
            return;
        };
        let now = Instant::now();
        let expired = {
            let membership = self.machine.membership();
            let mut leases = self.leases.borrow_mut();
            leases.lead(term, now);
            let members = membership
                .members
                .iter()
                .map(|member| &member.node.id)
                .filter(|node| *node != self.config.local());
            leases.expired(members, now)
        };
        for node in expired {
            tracing::warn!(%node, "lease expired: removing the member");
            if let Err(err) = self.unregister(&node, false).await {
                tracing::warn!(%node, ?err, "could not remove a member whose lease expired");
            }
        }
    }
}
