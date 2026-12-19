use std::{collections::BTreeMap, rc::Rc, sync::Arc};

use openraft::async_runtime::WatchReceiver;
use tokio::{task::JoinHandle, time::Instant};
use v_core::{
    cluster::{
        ClusterConfig, ClusterError, ClusterNode, Member, Membership, MembershipConsensus,
        MembershipStatus, NodeId, RaftInbox,
    },
    utils::BoxedFuture,
};

use crate::{
    network::{ChangeError, RaftPeers, RaftRequest, RaftResponse},
    state_machine::MembershipStateMachine,
    types::Raft,
};

use super::{RaftSettings, handler::RequestHandler, inbox::ChannelInbox};

/// The consensus on membership of the local node, through openraft.
///
/// Its tasks run on the thread it was started on: the executor thread of the cluster actor.
pub struct RaftMembership {
    local: Member,
    config: Arc<ClusterConfig>,
    settings: RaftSettings,
    raft: Raft,
    handler: Rc<RequestHandler>,
    peers: RaftPeers,
    inbox: Arc<ChannelInbox>,
    machine: Rc<MembershipStateMachine>,
    tasks: Vec<JoinHandle<()>>,
}

impl RaftMembership {
    pub(crate) fn new(
        config: Arc<ClusterConfig>,
        settings: RaftSettings,
        raft: Raft,
        peers: RaftPeers,
        machine: Rc<MembershipStateMachine>,
        listener: v_core::cluster::MembershipListener,
    ) -> Result<Self, ClusterError> {
        let node = config
            .node(config.local())
            .cloned()
            .ok_or_else(|| ClusterError::UnknownLocalNode(config.local().clone()))?;
        let handler = Rc::new(RequestHandler::new(
            raft.clone(),
            Arc::clone(&config),
            Rc::clone(&machine),
        ));
        let (inbox, inbox_task) = ChannelInbox::start(Rc::clone(&handler));
        let mut changes = machine.subscribe();
        let listener_task = tokio::task::spawn_local(async move {
            while changes.changed().await.is_ok() {
                let membership = changes.borrow_and_update().clone();
                listener(membership).await;
            }
        });
        Ok(Self {
            local: Member {
                node,
                incarnation: settings.incarnation,
            },
            config,
            settings,
            raft,
            handler,
            peers,
            inbox: Arc::new(inbox),
            machine,
            tasks: vec![inbox_task, listener_task],
        })
    }

    fn leader(&self) -> Option<NodeId> {
        self.raft.metrics().borrow_watched().current_leader.clone()
    }

    /// Starts the consensus with the other voters, if the local node is a voter and its log
    /// is empty; every voter does so with the same voters, so they agree.
    async fn bootstrap(&self) {
        if !self.config.is_voter(self.config.local()) {
            return;
        }
        let voters: BTreeMap<NodeId, ClusterNode> = self
            .config
            .voters()
            .iter()
            .filter_map(|id| self.config.node(id).map(|node| (id.clone(), node.clone())))
            .collect();
        if let Err(err) = self.raft.initialize(voters).await {
            tracing::debug!(%err, "membership consensus already initialized");
        }
    }

    /// Sends a membership change to the leader: the one the local node knows of, or else each
    /// voter in turn, until one carries it out or [`RaftSettings::change_timeout`] passes.
    async fn change(&self, request: RaftRequest) -> Result<Membership, ClusterError> {
        let deadline = Instant::now() + self.settings.change_timeout;
        let voters = self.config.voters();
        let mut next_voter = 0;
        let mut hint: Option<NodeId> = None;
        loop {
            let target = hint.take().or_else(|| self.leader()).unwrap_or_else(|| {
                next_voter += 1;
                voters[next_voter % voters.len()].clone()
            });
            let answer = if target == *self.config.local() {
                self.handler.change(&request).await
            } else {
                self.remote_change(&target, &request).await
            };
            let failure = match answer {
                Ok(membership) => return Ok(membership),
                Err(ChangeError::NotLeader {
                    leader: Some(leader),
                }) if leader != target => {
                    hint = Some(leader);
                    continue;
                }
                Err(err) => err,
            };
            if Instant::now() >= deadline {
                return Err(failure.into());
            }
            next_voter += 1;
            tokio::time::sleep(self.settings.retry_pause).await;
        }
    }

    async fn remote_change(
        &self,
        target: &NodeId,
        request: &RaftRequest,
    ) -> Result<Membership, ChangeError> {
        let node = self
            .config
            .node(target)
            .ok_or_else(|| ChangeError::Failed(format!("{target} is no node of the cluster")))?;
        match self.peers.call(node, request).await {
            Ok(RaftResponse::Change(answer)) => answer,
            Ok(other) => Err(ChangeError::Failed(format!("{target} answered {other:?}"))),
            Err(err) => Err(ChangeError::Failed(err.to_string())),
        }
    }
}

impl MembershipConsensus for RaftMembership {
    fn inbox(&self) -> Arc<dyn RaftInbox> {
        Arc::clone(&self.inbox) as Arc<dyn RaftInbox>
    }

    fn join(&self) -> BoxedFuture<'_, Result<Membership, ClusterError>> {
        Box::pin(async move {
            self.bootstrap().await;
            self.change(RaftRequest::Join(self.local.clone())).await
        })
    }

    fn remove(&self, node: NodeId) -> BoxedFuture<'_, Result<Membership, ClusterError>> {
        Box::pin(self.change(RaftRequest::Remove(node)))
    }

    fn status(&self) -> MembershipStatus {
        MembershipStatus {
            leader: self.leader(),
            membership: self.machine.membership(),
        }
    }

    fn shutdown(&self) -> BoxedFuture<'_, ()> {
        Box::pin(async move {
            for task in &self.tasks {
                task.abort();
            }
            if let Err(err) = self.raft.shutdown().await {
                tracing::warn!(%err, "membership consensus did not stop cleanly");
            }
        })
    }
}
