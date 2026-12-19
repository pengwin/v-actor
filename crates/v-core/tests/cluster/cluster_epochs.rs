//! The directory over the in-memory network while the membership changes: a host that
//! answered a rebuild refuses an older owner, the ids of a fenced owner move to the others
//! with the callers that waited for them, and senders lose nothing while epochs change under
//! load over a network that loses and repeats directory requests.

use std::time::Duration;

use rstest::{fixture, rstest};
use test_log::test;
use tokio::task::JoinSet;

use v_core::{
    cluster::{
        ClusterConfig, ClusterError, ClusterNode, DirectoryCommand, DirectoryReply,
        DirectoryRequest, Membership, MembershipEvent, NodeId,
    },
    virtual_actor::VirtualActor,
};

use super::test_cluster::{
    Cluster, TestResult, cluster, expected, faulty_cluster, members, membership, per_sender, tasks,
};
use crate::actors::journal_actor::{AppendMessage, JournalVirtualActor, ThreadNameMessage};

/// An id that `node-c` owns while all three nodes are members.
#[fixture]
fn owned_by_c(members: Vec<ClusterNode>) -> u8 {
    let config = ClusterConfig::new(NodeId::new("node-a"), members)
        .unwrap_or_else(|err| panic!("config: {err}"));
    (0..=u8::MAX)
        .find(|id| {
            config
                .owner::<JournalVirtualActor>(id)
                .is_ok_and(|owner| owner.id.as_str() == "node-c")
        })
        .unwrap_or_else(|| panic!("node-c owns no id"))
}

/// Epoch 2: `node-c` was removed.
#[fixture]
fn without_c(mut membership: Membership) -> Membership {
    membership.epoch = 2;
    membership
        .members
        .retain(|member| member.node.id.as_str() != "node-c");
    membership
}

/// How many epochs pass while the senders write.
#[fixture]
fn epochs() -> u64 {
    10
}

/// A host that answered the rebuild of epoch 2 refuses an `Activate` of an owner of epoch 1,
/// and creates the instance for one of epoch 2.
#[rstest]
#[test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn a_host_that_answered_a_rebuild_refuses_an_older_owner(cluster: Cluster) -> TestResult {
    let host = &cluster.nodes[1].directory;
    let rebuilt = host
        .handle_request(DirectoryRequest {
            actor: JournalVirtualActor::name(),
            id: Vec::new(),
            epoch: 2,
            command: DirectoryCommand::Rebuild,
        })
        .await;
    let stale = host
        .handle(
            7,
            1,
            DirectoryCommand::Activate {
                generation: 1 << 32,
            },
        )
        .await;
    let current = host
        .handle(
            7,
            2,
            DirectoryCommand::Activate {
                generation: 2 << 32,
            },
        )
        .await;

    assert_eq!(
        rebuilt,
        DirectoryReply::Rebuilt {
            instances: Vec::new()
        }
    );
    assert_eq!(stale, DirectoryReply::StaleEpoch { barrier: 2 });
    assert_eq!(
        current,
        DirectoryReply::Activated {
            generation: 2 << 32
        }
    );
    assert_eq!(cluster.journal.constructed(), 1);
    cluster.shutdown().await
}

/// When the owner of an id fences itself and is removed, a caller that asked meanwhile waits,
/// and once the others applied the epoch without it, the new owner rebuilds and the caller
/// gets a new instance, started only after the fenced one ended.
#[rstest]
#[test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn the_ids_of_a_fenced_owner_move_on_with_the_callers_that_waited(
    cluster: Cluster,
    owned_by_c: u8,
    without_c: Membership,
) -> TestResult {
    cluster
        .address_of(2, owned_by_c)
        .ask(ThreadNameMessage)
        .await?;
    let fenced = cluster.nodes[2].lease.fence();
    cluster.nodes[2]
        .directory
        .apply(&MembershipEvent::Fenced { incarnation: 1 });
    tokio::time::timeout(Duration::from_secs(5), async {
        while cluster.journal.live() > 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await?;
    let address = cluster.address_of(0, owned_by_c);
    let caller = tokio::spawn(async move { address.ask(ThreadNameMessage).await });
    tokio::time::sleep(Duration::from_millis(200)).await;
    let waited = !caller.is_finished();
    cluster.apply(&without_c);
    let thread = caller.await??;

    assert_eq!(fenced, Some(1));
    assert!(waited, "the caller did not wait for the next epoch");
    assert!(thread.starts_with("node-a"), "{thread}");
    assert_eq!(cluster.journal.constructed(), 2);
    assert_eq!(cluster.journal.max_live(), 1);
    assert_eq!(cluster.nodes[0].directory.epoch(), 2);
    cluster.shutdown().await
}

/// Senders on every node write numbered messages while new epochs come one after another,
/// applied by the nodes at different times, and a balancer moves the actor, over a network
/// that loses and repeats directory requests: every message is handled once and in order,
/// and the actor never has two instances.
#[rstest]
#[test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn senders_lose_nothing_while_epochs_change(
    #[from(faulty_cluster)] cluster: Cluster,
    membership: Membership,
    epochs: u64,
    per_sender: u64,
    expected: Vec<u64>,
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
    tasks.spawn(async move {
        for step in 0..10 {
            tokio::time::sleep(Duration::from_millis(3)).await;
            directory.migrate(&7, &targets[(step + 1) % 3]).await?;
        }
        Ok(())
    });
    for epoch in 2..=epochs + 1 {
        let next = Membership {
            epoch,
            ..membership.clone()
        };
        for node in &cluster.nodes {
            tokio::time::sleep(Duration::from_millis(2)).await;
            node.directory
                .apply(&MembershipEvent::Changed(next.clone()));
        }
    }

    while let Some(result) = tasks.join_next().await {
        result??;
    }

    for node in 0..3 {
        assert_eq!(
            cluster.journal.sequences_of(node),
            expected,
            "sender {node}"
        );
    }
    assert_eq!(cluster.journal.max_live(), 1);
    assert!(
        cluster
            .nodes
            .iter()
            .all(|node| node.directory.epoch() == epochs + 1)
    );
    cluster.shutdown().await
}
