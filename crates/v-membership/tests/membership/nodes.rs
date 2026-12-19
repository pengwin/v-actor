//! Four nodes on local ports: three configured voters and one learner, each with a gate that
//! can cut the messages its consensus sends, and a record of the events of its cluster actor.

use std::{
    error::Error,
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use parking_lot::Mutex;
use tokio::net::TcpListener;
use v_core::{
    cluster::{
        ClusterConfig, ClusterError, ClusterNode, LeaseSettings, Membership, MembershipEvent,
        MembershipStatus, NodeId, RaftClient,
    },
    transport::TransportEndpoint,
    utils::BoxedSendFuture,
};
use v_membership::{RaftMembershipFactory, RaftSettings};
use v_runtime::{
    VRuntime, VRuntimeBuilder,
    actors::cluster::{
        ClusterVirtualActor, GetMembership, JoinCluster, RemoveNode, SubscribeMembership,
    },
};
use v_tcp_transport::TcpCluster;

pub type TestResult = Result<(), Box<dyn Error>>;

/// Upper bound for what a test waits for: an election, a removal, a shutdown.
pub const PATIENCE: Duration = Duration::from_secs(15);

pub const NAMES: [&str; 4] = ["n1", "n2", "n3", "n4"];

/// The events of a cluster actor, with when it got each.
pub type Events = Arc<Mutex<Vec<(Instant, MembershipEvent)>>>;

/// Sends the messages of a consensus on, unless the gate is cut.
struct GatedClient {
    inner: Arc<dyn RaftClient>,
    cut: Arc<AtomicBool>,
}

impl RaftClient for GatedClient {
    fn raft_call<'a>(
        &'a self,
        node: &'a ClusterNode,
        request: Vec<u8>,
    ) -> BoxedSendFuture<'a, Result<Vec<u8>, ClusterError>> {
        if self.cut.load(Ordering::SeqCst) {
            return Box::pin(async { Err(ClusterError::Transport("cut".to_owned())) });
        }
        self.inner.raft_call(node, request)
    }
}

/// A node of the cluster: its runtime, with the transport and the consensus on membership.
pub struct Node {
    pub id: NodeId,
    pub runtime: VRuntime,
    pub cut: Arc<AtomicBool>,
    pub events: Events,
}

impl Node {
    pub async fn status(&self) -> Result<MembershipStatus, Box<dyn Error>> {
        self.runtime
            .weak()
            .local_addr::<ClusterVirtualActor>(&())?
            .send_local(GetMembership.into())
            .await?
            .ok_or_else(|| "no consensus".into())
    }

    pub async fn join(&self) -> Result<Membership, Box<dyn Error>> {
        Ok(self
            .runtime
            .weak()
            .local_addr::<ClusterVirtualActor>(&())?
            .send_local(JoinCluster.into())
            .await??)
    }

    pub async fn remove(&self, node: &NodeId) -> Result<Membership, Box<dyn Error>> {
        Ok(self
            .runtime
            .weak()
            .local_addr::<ClusterVirtualActor>(&())?
            .send_local(RemoveNode(node.clone()).into())
            .await??)
    }

    /// Waits until the node applied a membership that `done` accepts.
    pub async fn applied(
        &self,
        done: impl Fn(&MembershipStatus) -> bool,
    ) -> Result<MembershipStatus, Box<dyn Error>> {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let status = self.status().await?;
            if done(&status) {
                return Ok(status);
            }
            if Instant::now() > deadline {
                return Err(format!("{}: still {status:?}", self.id).into());
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Waits for the first event `pick` takes, and returns it with when the actor got it.
    pub async fn event<T>(
        &self,
        pick: impl Fn(&MembershipEvent) -> Option<T>,
    ) -> Result<(Instant, T), Box<dyn Error>> {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let found = self
                .events
                .lock()
                .iter()
                .find_map(|(at, event)| pick(event).map(|picked| (*at, picked)));
            if let Some(found) = found {
                return Ok(found);
            }
            if Instant::now() > deadline {
                return Err(
                    format!("{}: no such event in {:?}", self.id, self.events.lock()).into(),
                );
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}

/// The nodes of the cluster, every one serving.
pub struct Cluster {
    pub nodes: Vec<Node>,
}

impl Cluster {
    pub async fn start(lease: LeaseSettings) -> Result<Self, Box<dyn Error>> {
        let mut listeners = Vec::new();
        for _ in NAMES {
            listeners.push(TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).await?);
        }
        let members: Vec<ClusterNode> = NAMES
            .iter()
            .zip(&listeners)
            .map(|(name, listener)| {
                let address = listener.local_addr().map(|address| address.to_string());
                address.map(|address| ClusterNode {
                    id: NodeId::new(name),
                    endpoint: TransportEndpoint::from(("tcp", address.as_str())),
                })
            })
            .collect::<Result<_, _>>()?;
        let mut nodes = Vec::new();
        for (name, listener) in NAMES.iter().zip(listeners) {
            let config =
                Arc::new(ClusterConfig::new(NodeId::new(name), members.clone())?.with_lease(lease));
            let cut = Arc::new(AtomicBool::new(false));
            let gate = Arc::clone(&cut);
            let transport = TcpCluster::new(config)
                .with_membership(Arc::new(RaftMembershipFactory::new(RaftSettings::new())))
                .with_raft_layer(Arc::new(move |inner| {
                    Arc::new(GatedClient {
                        inner,
                        cut: Arc::clone(&gate),
                    }) as Arc<dyn RaftClient>
                }));
            let runtime = transport.install(VRuntimeBuilder::default()).build(*name);
            transport
                .server()
                .start(
                    &runtime.weak(),
                    listener,
                    v_core::cluster::ClusterRegistry::default(),
                )
                .await?;
            let events: Events = Arc::new(Mutex::new(Vec::new()));
            let recorded = Arc::clone(&events);
            runtime
                .weak()
                .local_addr::<ClusterVirtualActor>(&())?
                .send_local(
                    SubscribeMembership(Arc::new(move |event| {
                        recorded.lock().push((Instant::now(), event));
                        Box::pin(async {})
                    }))
                    .into(),
                )
                .await?;
            nodes.push(Node {
                id: NodeId::new(name),
                runtime,
                cut,
                events,
            });
        }
        Ok(Self { nodes })
    }

    /// Every node joins, the voters first.
    pub async fn join(&self) -> Result<Membership, Box<dyn Error>> {
        let mut last = Membership::default();
        for node in &self.nodes {
            last = node.join().await?;
        }
        Ok(last)
    }

    pub async fn stop(self) -> TestResult {
        for node in self.nodes {
            node.runtime.shutdown(PATIENCE).await?;
        }
        Ok(())
    }
}
