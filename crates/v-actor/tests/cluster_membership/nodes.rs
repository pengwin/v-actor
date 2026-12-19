//! Four nodes on local ports that follow the membership: three configured voters and one
//! learner, each with a directory of journal actors subscribed to its cluster actor, and a
//! gate that can cut the messages its consensus sends.

use std::{
    error::Error,
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use tokio::net::TcpListener;
use v_actor::{
    actor::{ActorParameters, ActorRunnerParameters, Lifetime},
    cluster::{
        ClusterAddress, ClusterConfig, ClusterDirectory, ClusterError, ClusterNode,
        ClusterRegistry, LeaseSettings, Membership, MembershipStatus, NodeId, RaftClient,
    },
    executor::ExecutorName,
    prelude::VRuntimeBuilder,
    runtime::{
        VRuntime,
        actors::cluster::{ClusterVirtualActor, GetMembership, JoinCluster, SubscribeMembership},
    },
    transport::{
        TransportEndpoint,
        tcp::{PostcardCodec, TcpCluster, TcpClusterClient},
    },
    utils::BoxedSendFuture,
};
use v_membership::{RaftMembershipFactory, RaftSettings};

use super::cluster_actors::journal_actor::{Journal, JournalActorFactory, JournalVirtualActor};

pub type TestResult = Result<(), Box<dyn Error>>;

/// Upper bound for what a test waits for: an election, a removal, a rebuild.
pub const PATIENCE: Duration = Duration::from_secs(20);

pub const NAMES: [&str; 4] = ["n1", "n2", "n3", "n4"];

/// Local shards of every node.
const SHARDS: u32 = 2;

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

/// A node: its runtime with the transport and the consensus, and its directory.
pub struct Node {
    pub id: NodeId,
    pub runtime: VRuntime,
    pub directory: ClusterDirectory<JournalVirtualActor>,
    pub client: Arc<TcpClusterClient>,
    pub cut: Arc<AtomicBool>,
}

impl Node {
    async fn start(
        name: &str,
        members: &[ClusterNode],
        listener: TcpListener,
        lease: LeaseSettings,
        journal: &Arc<Journal>,
    ) -> Result<Self, Box<dyn Error>> {
        let id = NodeId::new(name);
        let config = Arc::new(ClusterConfig::new(id.clone(), members.to_vec())?.with_lease(lease));
        let cut = Arc::new(AtomicBool::new(false));
        let gate = Arc::clone(&cut);
        let transport = TcpCluster::new(Arc::clone(&config))
            .with_membership(Arc::new(RaftMembershipFactory::new(RaftSettings::new())))
            .with_raft_layer(Arc::new(move |inner| {
                Arc::new(GatedClient {
                    inner,
                    cut: Arc::clone(&gate),
                }) as Arc<dyn RaftClient>
            }));
        let shards: Vec<ExecutorName> = (0..SHARDS)
            .map(|shard| format!("{name}-shard-{shard}").into())
            .collect();
        let builder = shards
            .iter()
            .fold(VRuntimeBuilder::default(), |builder, shard| {
                builder.with_executor(shard.clone(), |registry| registry)
            });
        let runtime = transport.install(builder).build(name);
        let client = Arc::new(transport.client(&runtime.weak()));
        let params = ActorRunnerParameters::new(
            ActorParameters {
                mailbox_size: 16,
                lifetime: Lifetime::Pinned,
                ..Default::default()
            },
            JournalActorFactory {
                journal: Arc::clone(journal),
            },
        );
        let lease_handle = transport.lease().cloned().ok_or("no lease")?;
        let directory = ClusterDirectory::new(
            &runtime.weak(),
            config,
            Arc::clone(&client) as _,
            shards,
            params,
            PostcardCodec,
        )?
        .with_lease(lease_handle);
        let registry = ClusterRegistry::default();
        registry.register(&directory);
        transport
            .server()
            .register::<JournalVirtualActor>()
            .start(&runtime.weak(), listener, registry)
            .await?;
        runtime
            .weak()
            .local_addr::<ClusterVirtualActor>(&())?
            .send_local(SubscribeMembership(directory.membership_listener()).into())
            .await?;
        Ok(Self {
            id,
            runtime,
            directory,
            client,
            cut,
        })
    }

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

    /// An address of `id` that sends from this node.
    pub fn address(&self, id: u8) -> ClusterAddress<JournalVirtualActor, TcpClusterClient> {
        self.directory.address(&id, Arc::clone(&self.client))
    }

    /// Waits until the node applied a membership that `done` accepts and its directory
    /// follows that epoch. Returns the membership.
    pub async fn applied(
        &self,
        done: impl Fn(&Membership) -> bool,
    ) -> Result<Membership, Box<dyn Error>> {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let status = self.status().await?;
            if done(&status.membership) && self.directory.epoch() == status.membership.epoch {
                return Ok(status.membership);
            }
            if Instant::now() > deadline {
                return Err(format!(
                    "{}: still {status:?}, directory in {}",
                    self.id,
                    self.directory.epoch()
                )
                .into());
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

/// The nodes of the cluster, every one serving, and the journal of their actors.
pub struct Cluster {
    pub nodes: Vec<Node>,
    pub journal: Arc<Journal>,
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
        let journal = Arc::new(Journal::default());
        let mut nodes = Vec::new();
        for (name, listener) in NAMES.iter().zip(listeners) {
            nodes.push(Node::start(name, &members, listener, lease, &journal).await?);
        }
        Ok(Self { nodes, journal })
    }

    /// The first `count` nodes join, the voters first, and every one of them follows the
    /// membership that includes them all.
    pub async fn join(&self, count: usize) -> Result<Membership, Box<dyn Error>> {
        for node in &self.nodes[..count] {
            node.join().await?;
        }
        let joined: Vec<NodeId> = self.nodes[..count]
            .iter()
            .map(|node| node.id.clone())
            .collect();
        self.settled(|membership| joined.iter().all(|node| membership.is_member(node)))
            .await
    }

    /// Waits until every node that is a member follows a membership `done` accepts, the same
    /// on all of them. Returns it.
    pub async fn settled(
        &self,
        done: impl Fn(&Membership) -> bool,
    ) -> Result<Membership, Box<dyn Error>> {
        let first = self.nodes[0].applied(&done).await?;
        for node in &self.nodes[1..] {
            if first.is_member(&node.id) {
                node.applied(|membership| membership.epoch >= first.epoch)
                    .await?;
            }
        }
        Ok(first)
    }

    pub async fn stop(self) -> TestResult {
        for node in self.nodes {
            node.runtime.shutdown(PATIENCE).await?;
        }
        Ok(())
    }
}
