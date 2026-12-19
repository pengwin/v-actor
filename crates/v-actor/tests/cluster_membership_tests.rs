#![allow(missing_docs, clippy::future_not_send)]
#![recursion_limit = "256"]

//! Four nodes over TCP that follow the membership with leases of 2 s: when a node that hosts
//! actors and owns ids is cut off or killed, the others take its ids over by a rebuild and
//! reactivate its actors, and when a node joins it takes over the ids it wins by a rebuild,
//! while senders keep writing. An id never has two instances at once, and every sender's
//! messages are handled once and in order.

#[path = "cluster_actors/mod.rs"]
mod cluster_actors;

#[path = "cluster_membership/nodes.rs"]
mod nodes;

use std::time::Duration;

use rstest::{fixture, rstest};
use tokio::task::JoinSet;

use cluster_actors::journal_actor::{AppendMessage, JournalVirtualActor, ThreadNameMessage};
use nodes::{Cluster, PATIENCE, TestResult};
use v_actor::{
    cluster::{ClusterAddress, ClusterError, LeaseSettings, NodeId},
    transport::tcp::TcpClusterClient,
};

/// How the node that hosts the actors is lost.
#[derive(Debug, Clone, Copy)]
enum Loss {
    /// Its consensus messages are cut: it fences itself and is removed, but keeps running.
    Cut,
    /// Its runtime is shut down.
    Kill,
}

#[fixture]
fn lease() -> LeaseSettings {
    LeaseSettings::new(
        Duration::from_secs(2),
        Duration::from_millis(200),
        Duration::from_millis(400),
    )
    .unwrap_or_else(|err| panic!("{err}"))
}

#[fixture]
async fn cluster(lease: LeaseSettings) -> Cluster {
    Cluster::start(lease)
        .await
        .unwrap_or_else(|err| panic!("nodes: {err}"))
}

/// The actor ids; each has one sender, numbered as the id.
#[fixture]
fn ids() -> Vec<u8> {
    (0..12).collect()
}

/// Messages of each sender, one every 10 ms: they span the loss or the join.
#[fixture]
fn per_sender() -> u64 {
    300
}

/// The node that is lost: the learner.
#[fixture]
fn lost() -> NodeId {
    NodeId::new("n4")
}

#[fixture]
fn expected(per_sender: u64) -> Vec<u64> {
    (0..per_sender).collect()
}

#[fixture]
fn senders() -> JoinSet<Result<u64, ClusterError>> {
    JoinSet::new()
}

/// A sender that writes `count` numbered messages to its id through `address`, one every
/// 10 ms. A message the transport could not hand over is sent again: a killed host refuses
/// the connection. Returns how many were sent again.
struct Sender {
    address: ClusterAddress<JournalVirtualActor, TcpClusterClient>,
    id: u8,
    count: u64,
}

impl Sender {
    async fn run(self) -> Result<u64, ClusterError> {
        let mut again = 0;
        for sequence in 0..self.count {
            let message = || AppendMessage {
                sender: u32::from(self.id),
                sequence,
            };
            while let Err(err) = self.address.tell(message()).await {
                if !matches!(err, ClusterError::Transport(_)) {
                    return Err(err);
                }
                again += 1;
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        self.address.ask(ThreadNameMessage).await?;
        Ok(again)
    }
}

#[rstest]
#[case::cut(Loss::Cut)]
#[case::kill(Loss::Kill)]
#[test_log::test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn the_actors_of_a_lost_node_come_back_on_the_others(
    #[future(awt)] mut cluster: Cluster,
    #[case] loss: Loss,
    lost: NodeId,
    ids: Vec<u8>,
    per_sender: u64,
    expected: Vec<u64>,
    mut senders: JoinSet<Result<u64, ClusterError>>,
) -> TestResult {
    let joined = cluster.join(4).await?;
    for id in &ids {
        let thread = cluster.nodes[3].address(*id).ask(ThreadNameMessage).await?;
        assert!(thread.starts_with("n4"), "{thread}");
    }
    for id in &ids {
        let sender = Sender {
            address: cluster.nodes[usize::from(*id) % 3].address(*id),
            id: *id,
            count: per_sender,
        };
        senders.spawn(sender.run());
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    match loss {
        Loss::Cut => cluster.nodes[3]
            .cut
            .store(true, std::sync::atomic::Ordering::SeqCst),
        Loss::Kill => {
            if let Some(node) = cluster.nodes.pop() {
                node.runtime.shutdown(PATIENCE).await?;
            }
        }
    }
    let removed = cluster
        .settled(|membership| !membership.is_member(&lost))
        .await?;
    let mut again = 0;
    while let Some(sent) = senders.join_next().await {
        again += sent??;
    }
    let threads: Vec<String> = cluster.journal.threads();

    assert!(removed.epoch > joined.epoch);
    for id in &ids {
        let mut handled = cluster.journal.sequences_of(u32::from(*id));
        if matches!(loss, Loss::Kill) {
            // A message sent again may have reached the killed host before it died.
            handled.dedup();
        }
        assert_eq!(handled, expected, "sender {id}");
    }
    assert_eq!(cluster.journal.max_live_per_id(), 1);
    assert!(cluster.journal.max_live() <= ids.len());
    assert!(
        matches!(loss, Loss::Kill) || again == 0,
        "{again} sent again"
    );
    assert!(
        threads.iter().any(|thread| !thread.starts_with("n4")),
        "{threads:?}"
    );
    if matches!(loss, Loss::Cut) {
        // Once it reaches the others again, the node rejoins, after its instances ended, and
        // serves as a member of a later epoch.
        cluster.nodes[3]
            .cut
            .store(false, std::sync::atomic::Ordering::SeqCst);
        let back = cluster
            .settled(|membership| membership.is_member(&lost))
            .await?;
        let thread = cluster.nodes[3]
            .address(ids[0])
            .ask(ThreadNameMessage)
            .await?;
        assert!(back.epoch > removed.epoch);
        assert!(!thread.starts_with("n4"), "{thread}");
        assert_eq!(cluster.journal.max_live_per_id(), 1);
    }
    cluster.stop().await
}

/// A node that joins takes over the ids it wins by a rebuild from the reports of every
/// member: the instances stay where they run, no id gets a second one, and the senders that
/// write meanwhile lose nothing.
#[rstest]
#[test_log::test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn a_joining_node_takes_over_its_ids_by_a_rebuild(
    #[future(awt)] cluster: Cluster,
    ids: Vec<u8>,
    per_sender: u64,
    expected: Vec<u64>,
    mut senders: JoinSet<Result<u64, ClusterError>>,
) -> TestResult {
    let before = cluster.join(3).await?;
    for id in &ids {
        cluster.nodes[usize::from(*id) % 3]
            .address(*id)
            .ask(ThreadNameMessage)
            .await?;
    }
    for id in &ids {
        let sender = Sender {
            address: cluster.nodes[usize::from(*id) % 3].address(*id),
            id: *id,
            count: per_sender,
        };
        senders.spawn(sender.run());
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    cluster.nodes[3].join().await?;
    let after = cluster
        .settled(|membership| membership.members.len() == 4)
        .await?;
    let mut again = 0;
    while let Some(sent) = senders.join_next().await {
        again += sent??;
    }
    let owned_by_n4 = ids
        .iter()
        .filter(|id| {
            cluster.nodes[3]
                .directory
                .config()
                .owner::<JournalVirtualActor>(id)
                .is_ok_and(|owner| owner.id.as_str() == "n4")
        })
        .count();
    let mut placements = Vec::new();
    for id in &ids {
        placements.push(cluster.nodes[3].directory.resolve(id).await?);
    }

    assert!(after.epoch > before.epoch);
    assert!(owned_by_n4 > 0, "n4 owns none of the ids");
    for id in &ids {
        assert_eq!(
            cluster.journal.sequences_of(u32::from(*id)),
            expected,
            "sender {id}"
        );
    }
    assert_eq!(again, 0);
    assert_eq!(cluster.journal.constructed(), ids.len());
    assert_eq!(cluster.journal.max_live_per_id(), 1);
    assert!(
        placements
            .iter()
            .all(|placement| placement.node.as_str() != "n4"),
        "{placements:?}"
    );
    cluster.stop().await
}
