#![allow(missing_docs, clippy::future_not_send)]
#![recursion_limit = "256"]

//! Four nodes of a cluster on local ports, each with its own runtime and the TCP transport,
//! whose cluster actors agree on membership through Raft: three configured voters and one
//! learner. They elect a leader, register every node, remove a node and take it back, each
//! change in a later epoch, and elect another leader when the leader stops.

use std::{
    error::Error,
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};

use rstest::{fixture, rstest};
use tokio::net::TcpListener;
use v_core::{
    cluster::{ClusterConfig, ClusterNode, Membership, MembershipStatus, NodeId, RaftInbox},
    transport::TransportEndpoint,
};
use v_membership::{RaftMembershipFactory, RaftSettings};
use v_runtime::{
    VRuntime, VRuntimeBuilder,
    actors::cluster::{ClusterVirtualActor, GetMembership, GetRaftInbox, JoinCluster, RemoveNode},
};
use v_tcp_transport::TcpCluster;

type TestResult = Result<(), Box<dyn Error>>;

/// Upper bound for what a test waits for: an election, a shutdown.
const PATIENCE: Duration = Duration::from_secs(15);

const NAMES: [&str; 4] = ["n1", "n2", "n3", "n4"];

/// A node of the cluster: its runtime, with the transport and the consensus on membership.
struct Node {
    id: NodeId,
    runtime: VRuntime,
}

impl Node {
    async fn status(&self) -> Result<MembershipStatus, Box<dyn Error>> {
        self.runtime
            .weak()
            .local_addr::<ClusterVirtualActor>(&())?
            .send_local(GetMembership.into())
            .await?
            .ok_or_else(|| "no consensus".into())
    }

    async fn join(&self) -> Result<Membership, Box<dyn Error>> {
        Ok(self
            .runtime
            .weak()
            .local_addr::<ClusterVirtualActor>(&())?
            .send_local(JoinCluster.into())
            .await??)
    }

    async fn remove(&self, node: &NodeId) -> Result<Membership, Box<dyn Error>> {
        Ok(self
            .runtime
            .weak()
            .local_addr::<ClusterVirtualActor>(&())?
            .send_local(RemoveNode(node.clone()).into())
            .await??)
    }

    /// Waits until the node applied a membership that `done` accepts.
    async fn applied(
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
}

/// The nodes of the cluster, every one serving.
struct Cluster {
    nodes: Vec<Node>,
}

impl Cluster {
    async fn start() -> Result<Self, Box<dyn Error>> {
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
            let config = Arc::new(ClusterConfig::new(NodeId::new(name), members.clone())?);
            let transport = TcpCluster::new(config)
                .with_membership(Arc::new(RaftMembershipFactory::new(RaftSettings::new())));
            let runtime = transport.install(VRuntimeBuilder::default()).build(*name);
            transport
                .server()
                .start(
                    &runtime.weak(),
                    listener,
                    v_core::cluster::ClusterRegistry::default(),
                )
                .await?;
            nodes.push(Node {
                id: NodeId::new(name),
                runtime,
            });
        }
        Ok(Self { nodes })
    }

    /// Every node joins, the voters first.
    async fn join(&self) -> Result<Membership, Box<dyn Error>> {
        let mut last = Membership::default();
        for node in &self.nodes {
            last = node.join().await?;
        }
        Ok(last)
    }

    async fn stop(self) -> TestResult {
        for node in self.nodes {
            node.runtime.shutdown(PATIENCE).await?;
        }
        Ok(())
    }
}

#[fixture]
async fn cluster() -> Cluster {
    Cluster::start()
        .await
        .unwrap_or_else(|err| panic!("nodes: {err}"))
}

#[fixture]
fn ids() -> Vec<NodeId> {
    NAMES.iter().map(|name| NodeId::new(name)).collect()
}

/// After every node joined, every node applied the same membership: the three configured
/// voters, the fourth node a learner, four registered members, and one leader among the
/// voters.
#[rstest]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_node_agrees_on_voters_learners_and_members(
    #[future(awt)] cluster: Cluster,
    ids: Vec<NodeId>,
) -> TestResult {
    let joined = cluster.join().await?;
    let mut statuses = Vec::new();
    for node in &cluster.nodes {
        statuses.push(
            node.applied(|status| {
                status.membership.epoch >= joined.epoch && status.leader.is_some()
            })
            .await?,
        );
    }
    let inbox = cluster.nodes[3]
        .runtime
        .weak()
        .local_addr::<ClusterVirtualActor>(&())?
        .send_local(GetRaftInbox.into())
        .await?;
    cluster.stop().await?;

    let members: Vec<NodeId> = joined.members.iter().map(|m| m.node.id.clone()).collect();
    assert_eq!(members, ids);
    assert_eq!(joined.voters, ids[..3]);
    assert_eq!(joined.learners, ids[3..]);
    assert!(inbox.is_some_and(|inbox: Arc<dyn RaftInbox>| Arc::strong_count(&inbox) > 0));
    for status in statuses {
        assert_eq!(status.membership, joined);
        assert!(
            status
                .leader
                .is_some_and(|leader| ids[..3].contains(&leader))
        );
    }
    Ok(())
}

/// Removing the learner and taking it back are two changes, each in a later epoch, and every
/// node sees them.
#[rstest]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn removing_and_rejoining_a_node_moves_to_later_epochs(
    #[future(awt)] cluster: Cluster,
    ids: Vec<NodeId>,
) -> TestResult {
    let joined = cluster.join().await?;
    let removed = cluster.nodes[0].remove(&ids[3]).await?;
    let seen = cluster.nodes[1]
        .applied(|status| status.membership.epoch >= removed.epoch)
        .await?;
    let rejoined = cluster.nodes[3].join().await?;
    cluster.stop().await?;

    assert!(removed.epoch > joined.epoch);
    assert!(!removed.is_member(&ids[3]));
    assert_eq!(removed.learners, Vec::<NodeId>::new());
    assert_eq!(seen.membership, removed);
    assert!(rejoined.epoch > removed.epoch);
    assert!(rejoined.is_member(&ids[3]));
    assert_eq!(rejoined.learners, ids[3..]);
    Ok(())
}

/// When the leader stops, the two other voters elect one of them, and it carries out the
/// removal of the stopped node in a later epoch.
#[rstest]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_leader_takes_over_when_the_leader_stops(
    #[future(awt)] cluster: Cluster,
) -> TestResult {
    let joined = cluster.join().await?;
    let old = cluster.nodes[0]
        .applied(|status| status.leader.is_some())
        .await?
        .leader
        .ok_or("no leader")?;
    let mut nodes = cluster.nodes;
    let position = nodes
        .iter()
        .position(|node| node.id == old)
        .ok_or("leader is no node")?;
    nodes.remove(position).runtime.shutdown(PATIENCE).await?;
    let survivor = &nodes[0];
    let elected = survivor
        .applied(|status| status.leader.as_ref().is_some_and(|leader| *leader != old))
        .await?;
    let removed = survivor.remove(&old).await?;
    let seen = nodes[1]
        .applied(|status| status.membership.epoch >= removed.epoch)
        .await?;
    Cluster { nodes }.stop().await?;

    assert!(
        elected
            .leader
            .is_some_and(|leader| joined.voters.contains(&leader))
    );
    assert!(removed.epoch > joined.epoch);
    assert!(!removed.is_member(&old));
    assert!(!removed.voters.contains(&old));
    assert_eq!(seen.membership, removed);
    Ok(())
}
