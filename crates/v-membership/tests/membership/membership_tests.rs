//! Three voters and a learner elect a leader, register every node, remove a node and take it
//! back, each change in a later epoch, and elect another leader when the leader stops.

use std::sync::Arc;

use rstest::{fixture, rstest};
use v_cluster::{LeaseSettings, NodeId, RaftInbox};
use v_runtime::actors::cluster::{ClusterVirtualActor, GetRaftInbox};

use super::nodes::{Cluster, NAMES, PATIENCE, TestResult};

#[fixture]
async fn cluster() -> Cluster {
    Cluster::start(LeaseSettings::DEFAULT)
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
    // The removed node rejoins on its own as a new incarnation once the leader no longer knows
    // it, so a node that polls its status may first see a later epoch in which it is back.
    assert!(
        seen.membership == removed || seen.membership.is_member(&ids[3]),
        "{seen:?}"
    );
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
