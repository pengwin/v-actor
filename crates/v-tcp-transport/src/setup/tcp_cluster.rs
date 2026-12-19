use std::sync::Arc;

use tokio::runtime::Handle;
use v_core::{
    cluster::{ClusterConfig, Lease, MembershipConsensusFactory, RaftClient},
    runtime::RuntimeRef,
    transport::ServerTransport,
};
use v_runtime::{VRuntimeBuilder, actors::cluster::MembershipSetup};

use crate::{
    TcpClusterClient, TcpClusterServer, listener::ListenerActorFactory, peer::PeerActorFactory,
};

/// Wraps the client the consensus on membership sends through, for example to observe or to
/// drop its messages.
pub type RaftClientLayer = Arc<dyn Fn(Arc<dyn RaftClient>) -> Arc<dyn RaftClient> + Send + Sync>;

/// The consensus on membership of a transport, with the lease of the node it keeps.
#[derive(Clone)]
struct Consensus {
    factory: Arc<dyn MembershipConsensusFactory>,
    lease: Lease,
    layer: Option<RaftClientLayer>,
}

/// The TCP transport of the local node of a static cluster.
///
/// [`TcpCluster::install`] registers its actors on the executor of the runtime, all of them
/// pinned: the cluster actor, a peer actor per other node and the listener actor. After the runtime is
/// built, [`TcpCluster::client`] reaches the other nodes through the peer actors and
/// [`TcpClusterServer::start`] serves through the listener actor.
#[derive(Clone)]
pub struct TcpCluster {
    config: Arc<ClusterConfig>,
    io: Handle,
    membership: Option<Consensus>,
}

impl TcpCluster {
    /// The transport of the local node of `config`, whose connections run on the tokio
    /// runtime this is called on.
    ///
    /// # Panics
    ///
    /// Panics outside a tokio runtime; use [`TcpCluster::with_io`] there.
    #[must_use]
    pub fn new(config: Arc<ClusterConfig>) -> Self {
        Self::with_io(config, Handle::current())
    }

    /// The transport of the local node of `config`, whose connections run on `io`.
    ///
    /// The executors of the actor runtime are single threads; connections run on `io`
    /// instead, so that the I/O of every peer is not tied to one of them.
    #[must_use]
    pub const fn with_io(config: Arc<ClusterConfig>, io: Handle) -> Self {
        Self {
            config,
            io,
            membership: None,
        }
    }

    /// The transport of a cluster whose cluster actor runs the consensus on membership that
    /// `consensus` starts, with its messages over the connections of the peer actors. The
    /// consensus keeps the lease of the node: give [`TcpCluster::lease`] to the directories.
    #[must_use]
    pub fn with_membership(mut self, consensus: Arc<dyn MembershipConsensusFactory>) -> Self {
        self.membership = Some(Consensus {
            factory: consensus,
            lease: Lease::new(),
            layer: None,
        });
        self
    }

    /// Sends the messages of the consensus on membership through `layer` around the TCP client;
    /// without [`TcpCluster::with_membership`] first, it does nothing.
    #[must_use]
    pub fn with_raft_layer(mut self, layer: RaftClientLayer) -> Self {
        if let Some(consensus) = &mut self.membership {
            consensus.layer = Some(layer);
        }
        self
    }

    /// The lease of the node, kept by the consensus on membership; `None` without one.
    #[must_use]
    pub fn lease(&self) -> Option<&Lease> {
        self.membership.as_ref().map(|consensus| &consensus.lease)
    }

    /// The configuration of the cluster.
    #[must_use]
    pub const fn config(&self) -> &Arc<ClusterConfig> {
        &self.config
    }

    /// Registers the pinned actors of the transport and the cluster actor with `builder`.
    #[must_use]
    pub fn install<S: ServerTransport>(&self, builder: VRuntimeBuilder<S>) -> VRuntimeBuilder<S> {
        let builder = match &self.membership {
            None => builder.with_cluster(Arc::clone(&self.config)),
            Some(consensus) => {
                let layer = consensus.layer.clone();
                builder.with_cluster_membership(
                    Arc::clone(&self.config),
                    MembershipSetup {
                        consensus: Arc::clone(&consensus.factory),
                        client: Arc::new(move |runtime: &RuntimeRef| {
                            let client: Arc<dyn RaftClient> =
                                Arc::new(TcpClusterClient::new(runtime));
                            match &layer {
                                Some(layer) => layer(client),
                                None => client,
                            }
                        }),
                        lease: consensus.lease.clone(),
                    },
                )
            }
        };
        builder.with_runtime_actors(|registry| {
            registry
                .register(PeerActorFactory::new(
                    Arc::clone(&self.config),
                    self.io.clone(),
                ))
                .register(ListenerActorFactory::new(self.io.clone()))
        })
    }

    /// The client of the local node, on the runtime `install` set up.
    #[must_use]
    pub fn client(&self, runtime: &RuntimeRef) -> TcpClusterClient {
        TcpClusterClient::new(runtime)
    }

    /// The server of the local node, without message routes.
    #[must_use]
    pub fn server(&self) -> TcpClusterServer {
        TcpClusterServer::new(&self.config)
    }
}
