#![allow(missing_docs, clippy::future_not_send)]
#![recursion_limit = "256"]

//! Three cluster nodes in one process, each with its own runtime and server on a local port,
//! talking over a real transport the way separate processes would: HTTP with JSON, or the
//! binary TCP transport.

#[path = "cluster_actors/mod.rs"]
mod cluster_actors;

use std::{sync::Arc, time::Duration};

use rstest::{fixture, rstest};
use tokio::{net::TcpListener, task::JoinSet};

use cluster_actors::journal_actor::{
    AppendMessage, Journal, JournalActorFactory, JournalVirtualActor, ThreadNameMessage,
};
use v_actor::{
    actor::ActorParameters,
    cluster::{
        ClusterAddress, ClusterConfig, ClusterDirectory, ClusterError, ClusterNode,
        ClusterRegistry, JsonCodec, NodeId,
    },
    executor::ExecutorName,
    message::{FromMessage, Message},
    prelude::VRuntimeBuilder,
    runtime::VRuntime,
    transport::{
        TransportEndpoint,
        clients::reqwest_cluster::ReqwestClusterClient,
        servers::axum_cluster::ClusterRouter,
        tcp::{PostcardCodec, TcpCluster, TcpClusterClient},
    },
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Local shards of every node.
const SHARDS: u32 = 2;

/// Upper bound for the graceful shutdown that ends a test.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);

/// The transport between the nodes.
#[derive(Clone, Copy, Debug)]
enum Wire {
    Http,
    Tcp,
}

/// An address on one node, over either transport.
enum Address {
    Http(ClusterAddress<JournalVirtualActor, ReqwestClusterClient>),
    Tcp(ClusterAddress<JournalVirtualActor, TcpClusterClient>),
}

impl Address {
    async fn ask<M>(&self, message: M) -> Result<M::Result, ClusterError>
    where
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        <JournalVirtualActor as v_actor::prelude::VirtualActor>::Envelope: FromMessage<M>,
    {
        match self {
            Self::Http(address) => address.ask(message).await,
            Self::Tcp(address) => address.ask(message).await,
        }
    }

    async fn tell<M>(&self, message: M) -> Result<(), ClusterError>
    where
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        <JournalVirtualActor as v_actor::prelude::VirtualActor>::Envelope: FromMessage<M>,
    {
        match self {
            Self::Http(address) => address.tell(message).await,
            Self::Tcp(address) => address.tell(message).await,
        }
    }
}

/// One node: its runtime and its directory of journal actors.
struct Node {
    id: NodeId,
    runtime: VRuntime,
    directory: ClusterDirectory<JournalVirtualActor>,
}

/// Three nodes whose journal actors all write into one journal.
struct Cluster {
    wire: Wire,
    nodes: Vec<Node>,
    http: Arc<ReqwestClusterClient>,
    /// The TCP client of every node: a client says hello as its node.
    tcp: Vec<Arc<TcpClusterClient>>,
    journal: Arc<Journal>,
}

impl Cluster {
    fn address(&self, node: usize) -> Address {
        let directory = &self.nodes[node].directory;
        match self.wire {
            Wire::Http => Address::Http(directory.address(&7, Arc::clone(&self.http))),
            Wire::Tcp => Address::Tcp(directory.address(&7, Arc::clone(&self.tcp[node]))),
        }
    }

    async fn shutdown(self) -> TestResult {
        for node in self.nodes {
            node.runtime.shutdown(SHUTDOWN_TIMEOUT).await?;
        }
        Ok(())
    }
}

/// Starts three nodes that talk over `wire`.
#[fixture]
async fn cluster(#[default(Wire::Http)] wire: Wire) -> Cluster {
    let mut listeners = Vec::new();
    let mut members = Vec::new();
    for name in ["node-a", "node-b", "node-c"] {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .unwrap_or_else(|err| panic!("bind: {err}"));
        let address = listener
            .local_addr()
            .unwrap_or_else(|err| panic!("address: {err}"));
        let endpoint = match wire {
            Wire::Http => TransportEndpoint::from(("http", format!("http://{address}").as_str())),
            Wire::Tcp => TransportEndpoint::from(("tcp", address.to_string().as_str())),
        };
        members.push(ClusterNode {
            id: NodeId::new(name),
            endpoint,
        });
        listeners.push(listener);
    }
    let http = Arc::new(ReqwestClusterClient::new().unwrap_or_else(|err| panic!("{err}")));
    let mut tcp = Vec::new();
    let journal = Arc::new(Journal::default());
    let mut nodes = Vec::new();
    for (member, listener) in members.iter().zip(listeners) {
        let shards: Vec<ExecutorName> = (0..SHARDS)
            .map(|shard| format!("{}-shard-{shard}", member.id).into())
            .collect();
        let config = Arc::new(
            ClusterConfig::new(member.id.clone(), members.clone())
                .unwrap_or_else(|err| panic!("config: {err}")),
        );
        let transport = TcpCluster::new(Arc::clone(&config));
        let builder = shards
            .iter()
            .fold(VRuntimeBuilder::default(), |builder, name| {
                builder.with_executor(name.clone(), |registry| registry)
            });
        let runtime = match wire {
            Wire::Http => builder,
            Wire::Tcp => transport.install(builder),
        }
        .build(member.id.as_str());
        let client = Arc::new(transport.client(&runtime.weak()));
        tcp.push(Arc::clone(&client));
        let params = v_actor::actor::ActorRunnerParameters::new(
            ActorParameters {
                mailbox_size: 16,
                lifetime: v_actor::actor::Lifetime::Pinned,
                ..Default::default()
            },
            JournalActorFactory {
                journal: Arc::clone(&journal),
            },
        );
        let directory = match wire {
            Wire::Http => ClusterDirectory::new(
                &runtime.weak(),
                Arc::clone(&config),
                Arc::clone(&http) as _,
                shards,
                params,
                JsonCodec,
            ),
            Wire::Tcp => ClusterDirectory::new(
                &runtime.weak(),
                Arc::clone(&config),
                client as _,
                shards,
                params,
                PostcardCodec,
            ),
        }
        .unwrap_or_else(|err| panic!("directory: {err}"));
        let registry = ClusterRegistry::default();
        registry.register(&directory);
        match wire {
            Wire::Http => {
                let router = ClusterRouter::default()
                    .register::<JournalVirtualActor>()
                    .build(registry);
                tokio::spawn(async move { axum::serve(listener, router).await });
            }
            Wire::Tcp => {
                transport
                    .server()
                    .register::<JournalVirtualActor>()
                    .start(&runtime.weak(), listener, registry)
                    .await
                    .unwrap_or_else(|err| panic!("serve: {err}"));
            }
        }
        nodes.push(Node {
            id: member.id.clone(),
            runtime,
            directory,
        });
    }
    Cluster {
        wire,
        nodes,
        http,
        tcp,
        journal,
    }
}

/// Messages each sender writes; there is one sender on every node.
#[fixture]
fn per_sender() -> u64 {
    500
}

#[fixture]
fn expected(per_sender: u64) -> Vec<u64> {
    (0..per_sender).collect()
}

#[fixture]
fn tasks() -> JoinSet<Result<(), ClusterError>> {
    JoinSet::new()
}

/// Migrations between nodes while the senders write.
#[fixture]
fn migrations() -> usize {
    20
}

#[rstest]
#[case::http(cluster(Wire::Http))]
#[case::tcp(cluster(Wire::Tcp))]
#[test_log::test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn every_node_reaches_the_one_instance(
    #[future(awt)]
    #[case]
    cluster: Cluster,
) -> TestResult {
    let first = cluster.address(1).ask(ThreadNameMessage).await?;
    let from_a = cluster.address(0).ask(ThreadNameMessage).await?;
    let from_c = cluster.address(2).ask(ThreadNameMessage).await?;

    assert!(first.starts_with("node-b"), "{first}");
    assert_eq!(from_a, first);
    assert_eq!(from_c, first);
    assert_eq!(cluster.journal.constructed(), 1);
    cluster.shutdown().await
}

#[rstest]
#[case::http(cluster(Wire::Http))]
#[case::tcp(cluster(Wire::Tcp))]
#[test_log::test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn migration_moves_the_instance_to_another_node(
    #[future(awt)]
    #[case]
    cluster: Cluster,
) -> TestResult {
    let address = cluster.address(0);
    address.ask(ThreadNameMessage).await?;

    cluster.nodes[1]
        .directory
        .migrate(&7, &cluster.nodes[2].id)
        .await?;
    let thread = address.ask(ThreadNameMessage).await?;

    assert!(thread.starts_with("node-c"), "{thread}");
    assert_eq!(cluster.journal.constructed(), 2);
    assert_eq!(cluster.journal.max_live(), 1);
    assert_eq!(cluster.journal.max_live_per_id(), 1);
    cluster.shutdown().await
}

/// Senders on every node write numbered messages while a balancer moves the actor between
/// the nodes: every message is handled once, those of each sender in the order they were
/// sent, and the actor never has two instances.
#[rstest]
#[case::http(cluster(Wire::Http))]
#[case::tcp(cluster(Wire::Tcp))]
#[test_log::test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn migration_between_nodes_loses_nothing_and_keeps_order(
    #[future(awt)]
    #[case]
    cluster: Cluster,
    per_sender: u64,
    expected: Vec<u64>,
    migrations: usize,
    mut tasks: JoinSet<Result<(), ClusterError>>,
) -> TestResult {
    for node in 0..3_u32 {
        let address = cluster.address(node as usize);
        tasks.spawn(async move {
            for sequence in 0..per_sender {
                address
                    .tell(AppendMessage {
                        sender: node,
                        sequence,
                    })
                    .await?;
            }
            address.ask(ThreadNameMessage).await?;
            Ok(())
        });
    }
    let directory = cluster.nodes[2].directory.clone();
    let targets: Vec<NodeId> = cluster.nodes.iter().map(|node| node.id.clone()).collect();
    let balancer = tokio::spawn(async move {
        for step in 0..migrations {
            tokio::time::sleep(Duration::from_millis(5)).await;
            directory.migrate(&7, &targets[(step + 1) % 3]).await?;
        }
        Ok::<(), ClusterError>(())
    });

    while let Some(result) = tasks.join_next().await {
        result??;
    }
    balancer.await??;

    for node in 0..3 {
        assert_eq!(
            cluster.journal.sequences_of(node),
            expected,
            "sender {node}"
        );
    }
    assert_eq!(cluster.journal.max_live(), 1);
    assert_eq!(cluster.journal.max_live_per_id(), 1);
    assert!(cluster.journal.threads().len() > 1, "the actor never moved");
    cluster.shutdown().await
}
