use std::{collections::HashMap, sync::Arc};

use v_core::{
    actor::Actor,
    cluster::{
        ClusterConfig, Membership, MembershipConsensus, MembershipListener, NodeId, PeerStatus,
    },
    context::{ActorContext, MessageContext},
    message::{Message, MessageHandler},
};

use super::{
    messages::{ClusterDescription, DescribeCluster, PeerChanged},
    virtual_actor::ClusterVirtualActor,
};

/// Keeps the configuration of the static cluster and the last status of every peer.
///
/// Transports push the status of their peers here; observers ask with [`DescribeCluster`].
/// Membership and balancing, once the cluster has them, belong here as well: they change
/// rarely, depend on order and keep state, which is what an actor serialises.
pub struct ClusterActor {
    config: Arc<ClusterConfig>,
    peers: HashMap<NodeId, PeerStatus>,
    pub(super) consensus: Option<Box<dyn MembershipConsensus>>,
    pub(super) membership: Option<Membership>,
    pub(super) subscribers: Vec<MembershipListener>,
}

impl ClusterActor {
    /// Creates the actor of the local node of `config`, without peer statuses.
    #[must_use]
    pub fn new(
        config: Arc<ClusterConfig>,
        consensus: Option<Box<dyn MembershipConsensus>>,
    ) -> Self {
        Self {
            config,
            peers: HashMap::new(),
            consensus,
            membership: None,
            subscribers: Vec::new(),
        }
    }

    pub(super) fn local(&self) -> &NodeId {
        self.config.local()
    }
}

impl Actor for ClusterActor {
    type VirtualActor = ClusterVirtualActor;

    fn name() -> v_core::virtual_actor::ActorName {
        static NAME: v_core::virtual_actor::ActorName =
            v_core::prelude::actor_name_literal!("ClusterActor");
        NAME.clone()
    }

    async fn on_shutdown(&mut self) {
        if let Some(consensus) = self.consensus.take() {
            consensus.shutdown().await;
        }
    }
}

impl MessageHandler<DescribeCluster> for ClusterActor {
    async fn handle(
        &mut self,
        _: MessageContext<DescribeCluster>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> <DescribeCluster as Message>::Result {
        ClusterDescription {
            local: self.config.local().clone(),
            nodes: self.config.nodes().to_vec(),
            fingerprint: self.config.fingerprint(),
            peers: self
                .config
                .nodes()
                .iter()
                .filter_map(|node| self.peers.get(&node.id).cloned())
                .collect(),
        }
    }
}

impl MessageHandler<PeerChanged> for ClusterActor {
    async fn handle(
        &mut self,
        message: MessageContext<PeerChanged>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> <PeerChanged as Message>::Result {
        let PeerChanged(status) = message.message;
        self.peers.insert(status.node.clone(), status);
    }
}
