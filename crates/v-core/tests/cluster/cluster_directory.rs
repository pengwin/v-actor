use std::{sync::Arc, time::Duration};

use rstest::{fixture, rstest};
use test_log::test;
use tokio::task::JoinSet;

use v_core::{
    actor::{ActorParameters, ActorRunnerParameters},
    cluster::{
        ClusterAddress, ClusterConfig, ClusterDirectory, ClusterError, ClusterNode,
        ClusterRegistry, DirectoryCommand, DirectoryReply, JsonCodec, Lease, NodeId,
    },
    executor::{
        ExecutorName, registry::ExecutorRegistryBuilder,
        single_threaded::SingleThreadedExecutorParams,
    },
    registry::RegistryBuilder,
    runtime::{Runtime, RuntimeConfig},
    transport::TransportEndpoint,
};

use super::memory_net::MemoryNet;
use crate::actors::journal_actor::{
    AppendMessage, Journal, JournalActorFactory, JournalVirtualActor, ThreadNameMessage,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Local shards of every node.
const SHARDS: u32 = 2;

/// One node of the test cluster: its runtime, its directory of journal actors and the lease
/// the directory follows, held for an hour unless a test fences it.
struct Node {
    id: NodeId,
    runtime: Runtime,
    directory: ClusterDirectory<JournalVirtualActor>,
    lease: Lease,
}

/// Three nodes in one process, joined by an in-memory network, whose journal actors all
/// write into one journal.
struct Cluster {
    nodes: Vec<Node>,
    net: Arc<MemoryNet>,
    journal: Arc<Journal>,
}

impl Cluster {
    fn address(&self, node: usize) -> ClusterAddress<JournalVirtualActor, MemoryNet> {
        self.nodes[node]
            .directory
            .address(&7, Arc::clone(&self.net))
    }

    async fn shutdown(self) -> TestResult {
        for node in self.nodes {
            node.runtime.shutdown(Duration::from_secs(5)).await?;
        }
        Ok(())
    }
}

#[fixture]
fn node_ids() -> Vec<NodeId> {
    ["node-a", "node-b", "node-c"]
        .into_iter()
        .map(NodeId::new)
        .collect()
}

#[fixture]
fn members(node_ids: Vec<NodeId>) -> Vec<ClusterNode> {
    node_ids
        .into_iter()
        .map(|id| ClusterNode {
            endpoint: TransportEndpoint::from(("memory", id.as_str())),
            id,
        })
        .collect()
}

/// A network that delivers everything once.
#[fixture]
fn net() -> MemoryNet {
    MemoryNet::default()
}

#[fixture]
fn cluster(members: Vec<ClusterNode>, net: MemoryNet) -> Cluster {
    let net = Arc::new(net);
    let journal = Arc::new(Journal::default());
    let nodes = members
        .iter()
        .map(|member| {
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
                Arc::clone(&net) as _,
                shards,
                ActorRunnerParameters::new(
                    ActorParameters {
                        mailbox_size: 16,
                        lifetime: v_core::actor::Lifetime::Pinned,
                        ..Default::default()
                    },
                    JournalActorFactory {
                        journal: Arc::clone(&journal),
                    },
                ),
                JsonCodec,
            )
            .unwrap_or_else(|err| panic!("directory: {err}"));
            let lease = Lease::new();
            lease.hold(1, std::time::Instant::now() + Duration::from_secs(3_600));
            let directory = directory.with_lease(lease.clone());
            let registry = ClusterRegistry::default();
            registry.register(&directory);
            net.connect(member.id.clone(), registry);
            Node {
                id: member.id.clone(),
                runtime,
                directory,
                lease,
            }
        })
        .collect();
    Cluster {
        nodes,
        net,
        journal,
    }
}

/// The cluster over a network that loses and repeats directory requests.
#[fixture]
fn faulty_cluster(members: Vec<ClusterNode>) -> Cluster {
    cluster(members, MemoryNet::faulty())
}

/// Messages each sender writes; there is one sender on every node.
#[fixture]
fn per_sender() -> u64 {
    1_000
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
    30
}

#[rstest]
#[case(0)]
#[case(1)]
#[case(2)]
#[test_log::test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn a_new_instance_runs_on_the_node_that_asked_for_it(
    cluster: Cluster,
    #[case] node: usize,
) -> TestResult {
    let thread = cluster.address(node).ask(ThreadNameMessage).await?;

    assert!(
        thread.starts_with(cluster.nodes[node].id.as_str()),
        "{thread}"
    );
    let placement = cluster.nodes[(node + 1) % 3].directory.resolve(&7).await?;
    assert_eq!(placement.node, cluster.nodes[node].id);
    cluster.shutdown().await
}

#[rstest]
#[test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn migration_moves_the_instance_to_another_node(cluster: Cluster) -> TestResult {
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

#[rstest]
#[test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn deactivated_instance_comes_back_on_the_next_message(cluster: Cluster) -> TestResult {
    let address = cluster.address(2);
    address.ask(ThreadNameMessage).await?;

    cluster.nodes[0].directory.deactivate(&7).await?;
    address.ask(ThreadNameMessage).await?;

    assert_eq!(cluster.journal.constructed(), 2);
    assert_eq!(cluster.journal.max_live(), 1);
    cluster.shutdown().await
}

/// Callers on every node send the first messages of an id at once, over a network that
/// loses and repeats directory requests: one instance starts.
#[rstest]
#[test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn concurrent_first_messages_from_every_node_start_one_instance(
    #[from(faulty_cluster)] cluster: Cluster,
    mut tasks: JoinSet<Result<(), ClusterError>>,
) -> TestResult {
    for node in 0..3_u32 {
        for sender in 0..3_u32 {
            let address = cluster.address(node as usize);
            tasks.spawn(async move {
                address
                    .ask(AppendMessage {
                        sender: node * 3 + sender,
                        sequence: 0,
                    })
                    .await
            });
        }
    }

    while let Some(result) = tasks.join_next().await {
        result??;
    }

    assert_eq!(cluster.journal.constructed(), 1);
    cluster.shutdown().await
}

/// Senders on every node write numbered messages while a balancer moves the actor between
/// the nodes, over a network that loses and repeats directory requests: every message is
/// handled once, those of each sender in the order they were sent, and the actor never has
/// two instances.
#[rstest]
#[test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn migration_between_nodes_loses_nothing_and_keeps_order(
    #[from(faulty_cluster)] cluster: Cluster,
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
    let directory = cluster.nodes[0].directory.clone();
    let targets: Vec<NodeId> = cluster.nodes.iter().map(|node| node.id.clone()).collect();
    let balancer = tokio::spawn(async move {
        for step in 0..migrations {
            tokio::time::sleep(Duration::from_millis(1)).await;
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

/// A request to an incompatible owner fails at once instead of being sent again forever; it
/// changes nothing, and once the nodes are compatible again everything works. The owner of
/// the id answers its own callers locally, so only the other two fail.
#[rstest]
#[test_log::test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn an_incompatible_owner_fails_requests_at_once(cluster: Cluster) -> TestResult {
    cluster.net.set_incompatible(true);
    let refused = tokio::time::timeout(
        Duration::from_secs(5),
        futures_lite::future::zip(
            cluster.address(0).ask(ThreadNameMessage),
            futures_lite::future::zip(
                cluster.address(1).ask(ThreadNameMessage),
                cluster.address(2).ask(ThreadNameMessage),
            ),
        ),
    )
    .await?;
    cluster.net.set_incompatible(false);
    let thread = cluster.address(0).ask(ThreadNameMessage).await?;

    let (first, (second, third)) = refused;
    let failed = [&first, &second, &third]
        .into_iter()
        .filter(|result| matches!(result, Err(ClusterError::Incompatible { .. })))
        .count();
    assert_eq!(failed, 2, "{first:?} {second:?} {third:?}");
    assert!(
        [first, second, third]
            .into_iter()
            .any(|result| result.is_ok_and(|owner| owner == thread)),
        "the owner hosts the one instance"
    );
    cluster.shutdown().await
}

/// A node that fences itself stops the instance it hosts, owns nothing and sends nothing, and
/// answers an `Activate` as an instance that is gone without creating one.
#[rstest]
#[test_log::test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn a_fenced_node_stops_its_instances_and_acts_no_more(cluster: Cluster) -> TestResult {
    cluster.address(1).ask(ThreadNameMessage).await?;
    let hosted = cluster.journal.live();

    let fenced = cluster.nodes[1].lease.fence();
    tokio::time::timeout(Duration::from_secs(5), async {
        while cluster.journal.live() > 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await?;
    let resolved = cluster.nodes[1].directory.resolve(&7).await;
    let activated = cluster.nodes[1]
        .directory
        .handle(
            7,
            DirectoryCommand::Activate {
                generation: 1 << 40,
            },
        )
        .await;

    assert_eq!((hosted, fenced), (1, Some(1)));
    assert!(
        matches!(resolved, Err(ClusterError::Fenced(_))),
        "{resolved:?}"
    );
    assert_eq!(
        activated,
        DirectoryReply::Released {
            generation: 1 << 40
        }
    );
    assert_eq!(cluster.journal.constructed(), 1);
    cluster.shutdown().await
}
