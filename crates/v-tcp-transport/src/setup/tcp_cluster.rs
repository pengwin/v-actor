use std::sync::Arc;

use tokio::runtime::Handle;
use v_core::{
    cluster::{ClusterConfig, MembershipConsensusFactory, RaftClient},
    runtime::RuntimeRef,
    transport::ServerTransport,
};
use v_runtime::{VRuntimeBuilder, actors::cluster::MembershipSetup};

use crate::{
    TcpClusterClient, TcpClusterServer, listener::ListenerActorFactory, peer::PeerActorFactory,
};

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
    membership: Option<Arc<dyn MembershipConsensusFactory>>,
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
    /// `consensus` starts, with its messages over the connections of the peer actors.
    #[must_use]
    pub fn with_membership(mut self, consensus: Arc<dyn MembershipConsensusFactory>) -> Self {
        self.membership = Some(consensus);
        self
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
            Some(consensus) => builder.with_cluster_membership(
                Arc::clone(&self.config),
                MembershipSetup {
                    consensus: Arc::clone(consensus),
                    client: Arc::new(|runtime: &RuntimeRef| {
                        Arc::new(TcpClusterClient::new(runtime)) as Arc<dyn RaftClient>
                    }),
                },
            ),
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
