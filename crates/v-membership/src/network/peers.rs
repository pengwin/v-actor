use std::{future::Future, sync::Arc};

use openraft::{
    OptionalSend, RaftNetworkFactory,
    errors::{ReplicationClosed, Unreachable},
    network::{RPCOption, v2::RaftNetworkV2},
};
use v_core::cluster::{ClusterNode, NodeId, RaftClient};

use crate::types::{
    AppendEntriesRequest, AppendResult, MembershipTypes, RpcError, Snapshot, SnapshotData,
    SnapshotResponse, StreamingError, Vote, VoteRequest, VoteResponse,
};

use super::{RaftRequest, RaftResponse};

/// The openraft network of the local node: every other node through the [`RaftClient`] of a
/// transport.
#[derive(Clone)]
pub struct RaftPeers {
    client: Arc<dyn RaftClient>,
}

impl RaftPeers {
    /// The network that sends through `client`.
    pub fn new(client: Arc<dyn RaftClient>) -> Self {
        Self { client }
    }

    /// Sends `request` to `node` and returns its answer.
    pub async fn call(
        &self,
        node: &ClusterNode,
        request: &RaftRequest,
    ) -> Result<RaftResponse, v_core::cluster::ClusterError> {
        let answer = self.client.raft_call(node, request.encode()?).await?;
        RaftResponse::decode(&answer)
    }
}

/// The channel to one other node.
pub struct PeerChannel {
    peers: RaftPeers,
    node: ClusterNode,
}

impl PeerChannel {
    async fn call(&self, request: &RaftRequest) -> Result<RaftResponse, RpcError> {
        self.peers
            .call(&self.node, request)
            .await
            .map_err(|err| RpcError::Unreachable(Unreachable::from_string(err)))
    }
}

fn unexpected(target: &NodeId, answer: &RaftResponse) -> RpcError {
    RpcError::Unreachable(Unreachable::from_string(format!(
        "{target} answered {answer:?}"
    )))
}

fn remote(reason: String) -> RpcError {
    RpcError::Unreachable(Unreachable::from_string(reason))
}

impl RaftNetworkFactory<MembershipTypes> for RaftPeers {
    type Network = PeerChannel;

    async fn new_client(&mut self, _: NodeId, node: &ClusterNode) -> PeerChannel {
        PeerChannel {
            peers: self.clone(),
            node: node.clone(),
        }
    }
}

impl RaftNetworkV2<MembershipTypes> for PeerChannel {
    type SnapshotData = SnapshotData;

    async fn append_entries(
        &mut self,
        request: AppendEntriesRequest,
        _: RPCOption,
    ) -> Result<AppendResult, RpcError> {
        match self.call(&RaftRequest::Append(request)).await? {
            RaftResponse::Append(Ok(reply)) => Ok(reply.into()),
            RaftResponse::Append(Err(reason)) => Err(remote(reason)),
            other => Err(unexpected(&self.node.id, &other)),
        }
    }

    async fn vote(&mut self, request: VoteRequest, _: RPCOption) -> Result<VoteResponse, RpcError> {
        match self.call(&RaftRequest::Vote(request)).await? {
            RaftResponse::Vote(Ok(reply)) => Ok(reply),
            RaftResponse::Vote(Err(reason)) => Err(remote(reason)),
            other => Err(unexpected(&self.node.id, &other)),
        }
    }

    async fn pre_vote(
        &mut self,
        request: VoteRequest,
        _: RPCOption,
    ) -> Result<VoteResponse, RpcError> {
        match self.call(&RaftRequest::PreVote(request)).await? {
            RaftResponse::Vote(Ok(reply)) => Ok(reply),
            RaftResponse::Vote(Err(reason)) => Err(remote(reason)),
            other => Err(unexpected(&self.node.id, &other)),
        }
    }

    async fn full_snapshot(
        &mut self,
        vote: Vote,
        snapshot: Snapshot,
        _: impl Future<Output = ReplicationClosed> + OptionalSend + 'static,
        _: RPCOption,
    ) -> Result<SnapshotResponse, StreamingError> {
        let request = RaftRequest::Snapshot {
            vote,
            meta: snapshot.meta,
            data: snapshot.snapshot.into_inner(),
        };
        match self.call(&request).await? {
            RaftResponse::Snapshot(Ok(reply)) => Ok(reply),
            RaftResponse::Snapshot(Err(reason)) => Err(remote(reason).into()),
            other => Err(unexpected(&self.node.id, &other).into()),
        }
    }
}
