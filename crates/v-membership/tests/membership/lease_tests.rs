//! Leases over real time: a lease of 2 s with a drift bound of 200 ms, renewed every 400 ms.
//! A healthy cluster removes nobody; a node cut off fences itself before the leader removes it,
//! then rejoins as a new incarnation; a new leader removes a stopped node no earlier than a
//! full lease and the drift after the old leader stopped.

use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

use rstest::{fixture, rstest};
use v_core::cluster::{LeaseSettings, LeaseState, MembershipEvent, NodeId};

use super::nodes::{Cluster, TestResult};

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

/// While every node renews, two full leases pass without a change: no node is removed or
/// fences itself, and every node holds its lease.
#[rstest]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_healthy_cluster_removes_nobody(
    #[future(awt)] cluster: Cluster,
    lease: LeaseSettings,
) -> TestResult {
    let joined = cluster.join().await?;
    tokio::time::sleep(lease.duration() * 2).await;
    let mut statuses = Vec::new();
    for node in &cluster.nodes {
        statuses.push(node.status().await?);
    }
    let fenced = cluster.nodes.iter().any(|node| {
        node.events
            .lock()
            .iter()
            .any(|(_, event)| matches!(event, MembershipEvent::Fenced { .. }))
    });
    cluster.stop().await?;

    assert!(!fenced);
    for status in statuses {
        assert_eq!(status.membership, joined);
        assert!(
            matches!(status.lease, LeaseState::Held { .. }),
            "{status:?}"
        );
    }
    Ok(())
}

/// The learner is cut off: it fences itself, and only after that the leader removes it in a
/// later epoch. Once it can talk again, it rejoins as a new incarnation.
#[rstest]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_node_cut_off_fences_itself_before_it_is_removed_and_rejoins(
    #[future(awt)] cluster: Cluster,
) -> TestResult {
    let joined = cluster.join().await?;
    let learner = &cluster.nodes[3];
    let old = joined
        .members
        .iter()
        .find(|member| member.node.id == learner.id)
        .map(|member| member.incarnation)
        .ok_or("the learner is no member")?;
    learner.cut.store(true, Ordering::SeqCst);
    let (fenced_at, fenced) = learner
        .event(|event| match event {
            MembershipEvent::Fenced { incarnation } => Some(*incarnation),
            _ => None,
        })
        .await?;
    let (removed_at, removed) = cluster.nodes[0]
        .event(|event| match event {
            MembershipEvent::Changed(membership)
                if membership.epoch > joined.epoch && !membership.is_member(&learner.id) =>
            {
                Some(membership.clone())
            }
            _ => None,
        })
        .await?;
    let while_cut = learner.status().await?.lease;
    learner.cut.store(false, Ordering::SeqCst);
    let (_, rejoined) = learner
        .event(|event| match event {
            MembershipEvent::Rejoined(member) => Some(member.clone()),
            _ => None,
        })
        .await?;
    let back = cluster.nodes[0]
        .applied(|status| status.membership.members.contains(&rejoined))
        .await?;
    let after = learner.status().await?.lease;
    cluster.stop().await?;

    assert_eq!(fenced, old);
    assert!(
        fenced_at < removed_at,
        "fenced {fenced_at:?}, removed {removed_at:?}"
    );
    assert!(removed.epoch > joined.epoch);
    assert_eq!(removed.voters, joined.voters);
    assert_eq!(while_cut, LeaseState::Fenced { incarnation: old });
    assert!(rejoined.incarnation > old);
    assert!(back.membership.epoch > removed.epoch);
    assert_eq!(
        after,
        LeaseState::Held {
            incarnation: rejoined.incarnation
        }
    );
    Ok(())
}

/// The leader stops. The voters elect another, which removes the stopped node only once a full
/// lease and the drift passed since it took over, so after the old leader stopped; the other
/// nodes keep their leases through the failover.
#[rstest]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_leader_removes_a_stopped_node_no_earlier_than_a_full_lease(
    #[future(awt)] cluster: Cluster,
    lease: LeaseSettings,
) -> TestResult {
    let joined = cluster.join().await?;
    let old: NodeId = cluster.nodes[0]
        .applied(|status| status.leader.is_some())
        .await?
        .leader
        .ok_or("no leader")?;
    let mut nodes = cluster.nodes;
    let position = nodes
        .iter()
        .position(|node| node.id == old)
        .ok_or("the leader is no node")?;
    let leader = nodes.remove(position);
    let stopped_at = Instant::now();
    leader.runtime.shutdown(super::nodes::PATIENCE).await?;
    let (removed_at, removed) = nodes[0]
        .event(|event| match event {
            MembershipEvent::Changed(membership)
                if membership.epoch > joined.epoch && !membership.is_member(&old) =>
            {
                Some(membership.clone())
            }
            _ => None,
        })
        .await?;
    let mut leases = Vec::new();
    for node in &nodes {
        leases.push(node.status().await?.lease);
    }
    let fenced = nodes.iter().any(|node| {
        node.events
            .lock()
            .iter()
            .any(|(_, event)| matches!(event, MembershipEvent::Fenced { .. }))
    });
    Cluster { nodes }.stop().await?;

    assert!(removed_at >= stopped_at + lease.removal_after());
    assert!(removed.epoch > joined.epoch);
    assert!(removed.voters.contains(&old), "a voter stays a voter");
    assert!(!fenced);
    assert!(
        leases
            .iter()
            .all(|lease| matches!(lease, LeaseState::Held { .. }))
    );
    Ok(())
}
