use std::collections::{BTreeMap, BTreeSet};

use openraft::{
    entry::RaftEntry,
    vote::{RaftLeaderIdExt, leader_id_adv::LeaderId},
};
use rstest::{fixture, rstest};
use v_core::{
    cluster::{ClusterNode, Member, NodeId},
    transport::TransportEndpoint,
};

use crate::types::{Entry, LogId, MembershipCommand};

use super::MembershipState;

#[fixture]
fn nodes() -> BTreeMap<NodeId, ClusterNode> {
    ["a", "b", "c"]
        .into_iter()
        .map(|name| {
            let node = ClusterNode {
                id: NodeId::new(name),
                endpoint: TransportEndpoint::from(("tcp", "127.0.0.1:1")),
            };
            (node.id.clone(), node)
        })
        .collect()
}

/// The log of a cluster with voters `a` and `b`, learner `c`, and `c` registered: a blank entry,
/// the membership entry and the registration.
#[fixture]
fn log(nodes: BTreeMap<NodeId, ClusterNode>) -> Vec<Entry> {
    let id = |index| LogId::new(LeaderId::new_committed(1, NodeId::new("a")), index);
    let voters = BTreeSet::from([NodeId::new("a"), NodeId::new("b")]);
    let member = Member {
        node: nodes[&NodeId::new("c")].clone(),
        incarnation: 7,
    };
    let membership = openraft::Membership::new(vec![voters], nodes)
        .unwrap_or_else(|err| panic!("membership: {err}"));
    vec![
        Entry::new_blank(id(1)),
        Entry::new_membership(id(2), membership),
        Entry::new_normal(id(3), MembershipCommand::Register(member.clone())),
        Entry::new_normal(id(4), MembershipCommand::Register(member)),
        Entry::new_normal(id(5), MembershipCommand::Unregister(NodeId::new("c"))),
    ]
}

#[fixture]
fn state() -> MembershipState {
    MembershipState::default()
}

/// Each entry that changes the membership starts an epoch at its index; a blank entry and a
/// registration that repeats the registered incarnation change nothing.
#[rstest]
#[case::blank(1, 0)]
#[case::voters_and_learners(2, 2)]
#[case::registration(3, 3)]
#[case::same_registration_again(4, 3)]
#[case::unregistration(5, 5)]
fn test_an_epoch_starts_at_every_change(
    mut state: MembershipState,
    log: Vec<Entry>,
    #[case] applied: usize,
    #[case] epoch: u64,
) {
    for entry in &log[..applied] {
        state.apply(entry);
    }

    assert_eq!(state.membership().epoch, epoch);
    assert_eq!(
        state.last_applied.map(|id| id.index()),
        Some(applied as u64)
    );
}

/// The membership lists the voters and the learners of the last membership entry, and the
/// registered members with their incarnation.
#[rstest]
fn test_the_membership_lists_voters_learners_and_members(
    mut state: MembershipState,
    log: Vec<Entry>,
) {
    for entry in &log[..3] {
        state.apply(entry);
    }
    let membership = state.membership();

    assert_eq!(membership.voters, [NodeId::new("a"), NodeId::new("b")]);
    assert_eq!(membership.learners, [NodeId::new("c")]);
    assert_eq!(
        membership
            .members
            .iter()
            .map(|member| (member.node.id.clone(), member.incarnation))
            .collect::<Vec<_>>(),
        [(NodeId::new("c"), 7)]
    );
}
