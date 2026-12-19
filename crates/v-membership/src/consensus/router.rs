use std::{cell::Cell, rc::Rc, sync::Arc, time::Instant};

use openraft::async_runtime::WatchReceiver;
use v_core::cluster::{ClusterConfig, ClusterError, Member, Membership, NodeId};

use crate::{
    network::{ChangeError, RaftPeers, RaftRequest, RaftResponse},
    types::Raft,
};

use super::{RaftSettings, handler::RequestHandler};

/// Sends requests meant for the leader: to the leader the local node knows of, or else to each
/// voter in turn. The local node answers its own requests without the network.
pub struct Router {
    config: Arc<ClusterConfig>,
    settings: RaftSettings,
    raft: Raft,
    handler: Rc<RequestHandler>,
    peers: RaftPeers,
    next_voter: Cell<usize>,
}

impl Router {
    pub const fn new(
        config: Arc<ClusterConfig>,
        settings: RaftSettings,
        raft: Raft,
        handler: Rc<RequestHandler>,
        peers: RaftPeers,
    ) -> Self {
        Self {
            config,
            settings,
            raft,
            handler,
            peers,
            next_voter: Cell::new(0),
        }
    }

    /// The leader, as far as the local node knows.
    pub fn leader(&self) -> Option<NodeId> {
        self.raft.metrics().borrow_watched().current_leader.clone()
    }

    /// The node to send to: `hint`, the known leader, or else the next voter.
    fn target(&self, hint: Option<NodeId>) -> NodeId {
        hint.or_else(|| self.leader()).unwrap_or_else(|| {
            let voters = self.config.voters();
            let next = self.next_voter.get().wrapping_add(1);
            self.next_voter.set(next);
            voters[next % voters.len()].clone()
        })
    }

    /// Sends `request` to `target` and returns its answer.
    async fn ask(
        &self,
        target: &NodeId,
        request: &RaftRequest,
    ) -> Result<RaftResponse, ChangeError> {
        if target == self.config.local() {
            return Ok(self.handler.respond(request.clone()).await);
        }
        let node = self
            .config
            .node(target)
            .ok_or_else(|| ChangeError::Failed(format!("{target} is no node of the cluster")))?;
        self.peers
            .call(node, request)
            .await
            .map_err(|err| ChangeError::Failed(err.to_string()))
    }

    /// Sends a membership change to the leader until one carries it out or
    /// [`RaftSettings::change_timeout`] passes. Returns the membership with the change and when
    /// the attempt that succeeded was sent.
    pub async fn change(
        &self,
        request: RaftRequest,
    ) -> Result<(Membership, Instant), ClusterError> {
        let deadline = tokio::time::Instant::now() + self.settings.change_timeout;
        let mut hint: Option<NodeId> = None;
        loop {
            let target = self.target(hint.take());
            let sent = Instant::now();
            let answer = match self.ask(&target, &request).await {
                Ok(RaftResponse::Change(answer)) => answer,
                Ok(other) => Err(ChangeError::Failed(format!("{target} answered {other:?}"))),
                Err(err) => Err(err),
            };
            let failure = match answer {
                Ok(membership) => return Ok((membership, sent)),
                Err(ChangeError::NotLeader {
                    leader: Some(leader),
                }) if leader != target => {
                    hint = Some(leader);
                    continue;
                }
                Err(err) => err,
            };
            if tokio::time::Instant::now() >= deadline {
                return Err(failure.into());
            }
            tokio::time::sleep(self.settings.retry_pause).await;
        }
    }

    /// Asks the leader once to renew the lease of `member`.
    pub async fn renew(&self, member: &Member) -> Result<(), ChangeError> {
        let target = self.target(None);
        match self
            .ask(&target, &RaftRequest::Renew(member.clone()))
            .await?
        {
            RaftResponse::Renew(answer) => answer,
            other => Err(ChangeError::Failed(format!("{target} answered {other:?}"))),
        }
    }
}
