//! Three nodes in one process joined by an in-memory network, whose directories follow the
//! membership of epoch 1, and the fixtures of the tests that use them.

use std::{sync::Arc, time::Duration};

use rstest::fixture;
use tokio::task::JoinSet;

use v_core::{
    actor::{ActorParameters, ActorRunnerParameters},
    cluster::{
        ClusterAddress, ClusterConfig, ClusterDirectory, ClusterError, ClusterNode,
        ClusterRegistry, JsonCodec, Lease, Member, Membership, MembershipEvent, NodeId,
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
use crate::actors::journal_actor::{Journal, JournalActorFactory, JournalVirtualActor};

pub type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Local shards of every node.
const SHARDS: u32 = 2;

/// One node of the test cluster: its runtime, its directory of journal actors and the lease
/// the directory follows, held for an hour unless a test fences it.
pub struct Node {
    pub id: NodeId,
    pub runtime: Runtime,
    pub directory: ClusterDirectory<JournalVirtualActor>,
    pub lease: Lease,
}

/// Three nodes in one process, joined by an in-memory network, whose journal actors all
/// write into one journal.
pub struct Cluster {
    pub nodes: Vec<Node>,
    pub net: Arc<MemoryNet>,
    pub journal: Arc<Journal>,
}

impl Cluster {
    pub fn address(&self, node: usize) -> ClusterAddress<JournalVirtualActor, MemoryNet> {
        self.address_of(node, 7)
    }

    /// An address of `id` that sends from `node`.
    pub fn address_of(
        &self,
        node: usize,
        id: u8,
    ) -> ClusterAddress<JournalVirtualActor, MemoryNet> {
        self.nodes[node]
            .directory
            .address(&id, Arc::clone(&self.net))
    }

    /// Every node applies `membership`, one after the other.
    pub fn apply(&self, membership: &Membership) {
        for node in &self.nodes {
            node.directory
                .apply(&MembershipEvent::Changed(membership.clone()));
        }
    }

    pub async fn shutdown(self) -> TestResult {
        for node in self.nodes {
            node.runtime.shutdown(Duration::from_secs(5)).await?;
        }
        Ok(())
    }
}

#[fixture]
pub fn node_ids() -> Vec<NodeId> {
    ["node-a", "node-b", "node-c"]
        .into_iter()
        .map(NodeId::new)
        .collect()
}

#[fixture]
pub fn members(node_ids: Vec<NodeId>) -> Vec<ClusterNode> {
    node_ids
        .into_iter()
        .map(|id| ClusterNode {
            endpoint: TransportEndpoint::from(("memory", id.as_str())),
            id,
        })
        .collect()
}

/// The membership of epoch 1, with every node.
#[fixture]
pub fn membership(members: Vec<ClusterNode>) -> Membership {
    Membership {
        epoch: 1,
        voters: Vec::new(),
        learners: Vec::new(),
        members: members
            .into_iter()
            .map(|node| Member {
                node,
                incarnation: 1,
            })
            .collect(),
    }
}

/// A network that delivers everything once.
#[fixture]
pub fn net() -> MemoryNet {
    MemoryNet::default()
}

/// Every node follows the membership of epoch 1, so the owners rebuild before they serve.
#[fixture]
pub fn cluster(members: Vec<ClusterNode>, membership: Membership, net: MemoryNet) -> Cluster {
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
            directory.apply(&MembershipEvent::Changed(membership.clone()));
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
pub fn faulty_cluster(members: Vec<ClusterNode>, membership: Membership) -> Cluster {
    cluster(members, membership, MemoryNet::faulty())
}

/// Messages each sender writes; there is one sender on every node.
#[fixture]
pub fn per_sender() -> u64 {
    1_000
}

#[fixture]
pub fn expected(per_sender: u64) -> Vec<u64> {
    (0..per_sender).collect()
}

#[fixture]
pub fn tasks() -> JoinSet<Result<(), ClusterError>> {
    JoinSet::new()
}

/// Migrations between nodes while the senders write.
#[fixture]
pub fn migrations() -> usize {
    30
}
