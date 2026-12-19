use rstest::{fixture, rstest};

use super::{
    ClusterNode, Member, Membership, NodeId,
    epochs::{Admission, Epochs, Phase},
    owner::Next,
    rendezvous_score,
};
use v_core::transport::TransportEndpoint;

#[fixture]
fn nodes() -> Vec<ClusterNode> {
    ["node-a", "node-b", "node-c"]
        .into_iter()
        .map(|id| ClusterNode {
            id: NodeId::new(id),
            endpoint: TransportEndpoint::from(("tcp", id)),
        })
        .collect()
}

/// The membership of epoch 7 with every node.
#[fixture]
fn membership(nodes: Vec<ClusterNode>) -> Membership {
    Membership {
        epoch: 7,
        voters: Vec::new(),
        learners: Vec::new(),
        members: nodes
            .into_iter()
            .map(|node| Member {
                node,
                incarnation: 1,
            })
            .collect(),
    }
}

/// The static view of `node-b`.
#[fixture]
fn fixed(nodes: Vec<ClusterNode>) -> Epochs<u32> {
    Epochs::fixed(NodeId::new("node-b"), &nodes)
}

/// The view of `node-b` while it waits for the membership.
#[fixture]
fn waiting(fixed: Epochs<u32>) -> Epochs<u32> {
    fixed.await_membership();
    fixed
}

/// The view of `node-b` once it applied `membership`.
#[fixture]
fn applied(waiting: Epochs<u32>, membership: Membership) -> Epochs<u32> {
    waiting.apply(&membership);
    waiting
}

/// The view of `node-b` serving in epoch 7 after a rebuild that found nothing.
#[fixture]
fn serving(applied: Epochs<u32>, owned: u64) -> Epochs<u32> {
    let _ = applied.admit(owned, 7);
    applied.finish(7, Vec::new());
    applied
}

/// A key `node-b` owns among all three nodes.
#[fixture]
fn owned() -> u64 {
    (0..1_000_000)
        .find(|key| {
            let b = rendezvous_score("node-b", *key);
            b > rendezvous_score("node-a", *key) && b > rendezvous_score("node-c", *key)
        })
        .unwrap_or_default()
}

/// A key `node-a` owns among all three nodes.
#[fixture]
fn foreign() -> u64 {
    (0..1_000_000)
        .find(|key| {
            let a = rendezvous_score("node-a", *key);
            a > rendezvous_score("node-b", *key) && a > rendezvous_score("node-c", *key)
        })
        .unwrap_or_default()
}

/// A static view serves in epoch 0 with every configured node as a member.
#[rstest]
fn test_a_static_view_serves_at_once(fixed: Epochs<u32>, owned: u64, foreign: u64) {
    assert!(matches!(fixed.admit(owned, 0), Admission::Serve(0)));
    assert!(matches!(fixed.admit(foreign, 0), Admission::NotOwner(0)));
    assert_eq!(
        fixed.owner(foreign).ok().flatten().map(|(_, node)| node.id),
        Some(NodeId::new("node-a"))
    );
    assert!(fixed.entry(&1, 0).is_some());
}

/// A view that waits for the membership owns nothing and names no owner.
#[rstest]
fn test_a_view_without_membership_is_not_ready(waiting: Epochs<u32>, owned: u64) {
    assert!(matches!(waiting.admit(owned, 0), Admission::NotReady));
    assert!(matches!(waiting.owner(owned), Ok(None)));
    assert_eq!(waiting.phase(), Phase::Unknown);
}

/// In a new epoch the first owner request drives the rebuild, later ones wait, and once it is
/// done the owner serves entries whose first generation comes from the epoch.
#[rstest]
fn test_an_owner_rebuilds_before_it_serves(applied: Epochs<u32>, owned: u64) {
    let first = applied.admit(owned, 7);
    let second = applied.admit(owned, 7);
    let before = applied.entry(&1, 7).is_none();
    let finished = applied.finish(7, Vec::new());
    let entry = applied.entry(&1, 7);

    assert!(matches!(first, Admission::Drive(7, _)));
    assert!(matches!(second, Admission::Wait(_)));
    assert!(before && finished);
    assert!(matches!(applied.admit(owned, 7), Admission::Serve(7)));
    assert_eq!(entry.map(|entry| entry.epoch()), Some(7));
}

/// A rebuild that its caller gave up is driven by the next caller.
#[rstest]
fn test_an_abandoned_rebuild_is_driven_again(applied: Epochs<u32>, owned: u64) {
    let _ = applied.admit(owned, 7);
    applied.abandon(7);

    assert!(matches!(applied.admit(owned, 7), Admission::Drive(7, _)));
}

/// An owner answers for the ids it does not own with its epoch, and does not answer a sender
/// of a later epoch than its own.
#[rstest]
fn test_an_owner_answers_only_for_its_ids_and_epochs(
    applied: Epochs<u32>,
    owned: u64,
    foreign: u64,
) {
    assert!(matches!(applied.admit(foreign, 7), Admission::NotOwner(7)));
    assert!(matches!(applied.admit(owned, 8), Admission::NotReady));
    assert!(matches!(applied.admit(owned, 3), Admission::Drive(7, _)));
}

/// A new epoch retires the entries of the previous one and is applied once only.
#[rstest]
fn test_a_new_epoch_retires_every_entry(serving: Epochs<u32>, mut membership: Membership) {
    let entry = serving.entry(&1, 7);
    let again = serving.apply(&membership);
    membership.epoch = 8;
    let later = serving.apply(&membership);

    assert!((!again) && later);
    assert!(matches!(
        entry.map(|entry| entry.progress()),
        Some(Next::Retired)
    ));
    assert_eq!(serving.phase(), Phase::Rebuilding { driven: false });
}

/// A node that is no member owns nothing.
#[rstest]
fn test_a_node_outside_the_membership_owns_nothing(
    applied: Epochs<u32>,
    mut membership: Membership,
    owned: u64,
) {
    membership.epoch = 8;
    membership
        .members
        .retain(|member| member.node.id.as_str() != "node-b");
    applied.apply(&membership);

    assert_eq!(applied.phase(), Phase::Outside);
    assert!(matches!(applied.admit(owned, 8), Admission::NotOwner(8)));
}

/// A fenced node owns nothing, and after it rejoined it waits for an epoch later than the one
/// it fenced in.
#[rstest]
fn test_a_fenced_node_serves_again_only_in_a_later_epoch(
    applied: Epochs<u32>,
    mut membership: Membership,
    owned: u64,
) {
    applied.fence();
    let fenced = applied.admit(owned, 7);
    let named = applied.owner(owned).is_err();
    applied.rejoin();
    let rejoined = applied.phase();
    membership.epoch = 9;
    applied.apply(&membership);

    assert!(matches!(fenced, Admission::Fenced) && named);
    assert_eq!(rejoined, Phase::Behind);
    assert!(matches!(applied.admit(owned, 9), Admission::Drive(9, _)));
}

/// A node that learned of a later epoch stops serving the current one.
#[rstest]
fn test_a_node_behind_stops_serving(serving: Epochs<u32>, owned: u64) {
    let served = serving.entry(&1, 7).is_some();
    serving.fall_behind(7);

    assert!(served);
    assert!(matches!(serving.admit(owned, 7), Admission::NotReady));
    assert!(serving.entry(&1, 7).is_none());
}
