#![allow(missing_docs, clippy::future_not_send)]
#![recursion_limit = "256"]

//! Three cluster nodes in one process, each with its own runtime and HTTP server on a local
//! port, talking over HTTP the way separate processes would.

#[path = "cluster_actors/mod.rs"]
mod cluster_actors;

use std::{sync::Arc, time::Duration};

use rstest::{fixture, rstest};
use test_log::test;
use tokio::{net::TcpListener, task::JoinSet};

use cluster_actors::journal_actor::{
    AppendMessage, Journal, JournalActorFactory, JournalVirtualActor, ThreadNameMessage,
};
use v_axum_transport::cluster::ClusterRouter;
use v_core::{
    actor::{ActorParameters, ActorRunnerParameters},
    cluster::{
        ClusterAddress, ClusterConfig, ClusterDirectory, ClusterError, ClusterNode,
        ClusterRegistry, JsonCodec, NodeId,
    },
    executor::{
        ExecutorName, registry::ExecutorRegistryBuilder,
        single_threaded::SingleThreadedExecutorParams,
    },
    registry::RegistryBuilder,
    runtime::{Runtime, RuntimeConfig},
    transport::TransportEndpoint,
};
use v_reqwest_transport::cluster::ReqwestClusterClient;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Local shards of every node.
const SHARDS: u32 = 2;

/// Upper bound for the graceful shutdown that ends a test.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);

/// One node: its runtime and its directory of journal actors, served over HTTP.
struct Node {
    id: NodeId,
    runtime: Runtime,
    directory: ClusterDirectory<JournalVirtualActor>,
}

/// Three nodes whose journal actors all write into one journal.
struct Cluster {
    nodes: Vec<Node>,
    client: Arc<ReqwestClusterClient>,
    journal: Arc<Journal>,
}

impl Cluster {
    fn address(&self, node: usize) -> ClusterAddress<JournalVirtualActor, ReqwestClusterClient> {
        self.nodes[node]
            .directory
            .address(&7, Arc::clone(&self.client))
    }

    async fn shutdown(self) -> TestResult {
        for node in self.nodes {
            node.runtime.shutdown(SHUTDOWN_TIMEOUT).await?;
        }
        Ok(())
    }
}

#[fixture]
async fn cluster() -> Cluster {
    let mut listeners = Vec::new();
    let mut members = Vec::new();
    for name in ["node-a", "node-b", "node-c"] {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .unwrap_or_else(|err| panic!("bind: {err}"));
        let url = format!(
            "http://{}",
            listener
                .local_addr()
                .unwrap_or_else(|err| panic!("address: {err}"))
        );
        members.push(ClusterNode {
            id: NodeId::new(name),
            endpoint: TransportEndpoint::from(("http", url.as_str())),
        });
        listeners.push(listener);
    }
    let client = Arc::new(ReqwestClusterClient::new().unwrap_or_else(|err| panic!("{err}")));
    let journal = Arc::new(Journal::default());
    let mut nodes = Vec::new();
    for (member, listener) in members.iter().zip(listeners) {
        let shards: Vec<ExecutorName> = (0..SHARDS)
            .map(|shard| format!("{}-shard-{shard}", member.id).into())
            .collect();
        let executors = shards
            .iter()
            .fold(ExecutorRegistryBuilder::default(), |builder, name| {
                builder.register(SingleThreadedExecutorParams {
                    name: name.clone(),
                    stack_size: None,
                    start_queue_limit: 64,
                })
            })
            .build();
        let runtime = Runtime::new(
            tracing::Span::none(),
            RuntimeConfig {
                task_start_timeout: Duration::from_secs(5),
                actor_shutdown_timeout: Duration::from_secs(5),
            },
            RegistryBuilder::default().build(),
            executors,
        );
        let config = ClusterConfig::new(member.id.clone(), members.clone())
            .unwrap_or_else(|err| panic!("config: {err}"));
        let directory = ClusterDirectory::new(
            &runtime.weak(),
            Arc::new(config),
            Arc::clone(&client) as _,
            shards,
            ActorRunnerParameters::new(
                ActorParameters {
                    mailbox_size: 16,
                    idle_timeout: None,
                    ..Default::default()
                },
                JournalActorFactory {
                    journal: Arc::clone(&journal),
                },
            ),
            JsonCodec,
        )
        .unwrap_or_else(|err| panic!("directory: {err}"));
        let registry = ClusterRegistry::default();
        registry.register(&directory);
        let router = ClusterRouter::default()
            .register::<JournalVirtualActor>()
            .build(registry);
        tokio::spawn(async move { axum::serve(listener, router).await });
        nodes.push(Node {
            id: member.id.clone(),
            runtime,
            directory,
        });
    }
    Cluster {
        nodes,
        client,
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
#[test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn every_node_reaches_the_one_instance(#[future(awt)] cluster: Cluster) -> TestResult {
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
#[test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn migration_moves_the_instance_to_another_node(
    #[future(awt)] cluster: Cluster,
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
    cluster.shutdown().await
}

/// Senders on every node write numbered messages over HTTP while a balancer moves the actor
/// between the nodes: every message is handled once, those of each sender in the order they
/// were sent, and the actor never has two instances.
#[rstest]
#[test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn migration_between_nodes_loses_nothing_and_keeps_order(
    #[future(awt)] cluster: Cluster,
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
    assert!(cluster.journal.threads().len() > 1, "the actor never moved");
    cluster.shutdown().await
}
