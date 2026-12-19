use std::time::{Duration, Instant};

use rstest::{fixture, rstest};
use v_core::cluster::{LeaseSettings, NodeId};

use super::LeaderLeases;

#[fixture]
fn settings() -> LeaseSettings {
    LeaseSettings::new(
        Duration::from_secs(10),
        Duration::from_millis(500),
        Duration::from_secs(3),
    )
    .unwrap_or_else(|err| panic!("{err}"))
}

#[fixture]
fn start() -> Instant {
    Instant::now()
}

#[fixture]
fn leases(settings: LeaseSettings, start: Instant) -> LeaderLeases {
    let mut leases = LeaderLeases::new(settings);
    leases.lead(1, start);
    leases
}

#[fixture]
fn members() -> Vec<NodeId> {
    ["a", "b"].into_iter().map(NodeId::new).collect()
}

/// A member that keeps renewing is never removed; one that stops is removed once the lease and
/// the drift passed since its last renewal, not a moment earlier.
#[rstest]
fn test_a_member_is_removed_a_lease_and_the_drift_after_its_last_renewal(
    mut leases: LeaderLeases,
    start: Instant,
    members: Vec<NodeId>,
) {
    for millis in (0..=30_000).step_by(3_000) {
        leases.renewed(NodeId::new("a"), start + Duration::from_millis(millis));
    }
    leases.renewed(NodeId::new("b"), start + Duration::from_secs(3));

    assert_eq!(
        leases.expired(&members, start + Duration::from_millis(13_499)),
        Vec::<NodeId>::new()
    );
    assert_eq!(
        leases.expired(&members, start + Duration::from_millis(13_500)),
        [NodeId::new("b")]
    );
    assert_eq!(
        leases.expired(&members, start + Duration::from_millis(40_499)),
        [NodeId::new("b")]
    );
}

/// A leader that takes over counts every lease from its takeover, whatever an earlier leader
/// granted; a follower removes nobody.
#[rstest]
fn test_a_new_leader_waits_a_full_lease_after_taking_over(
    mut leases: LeaderLeases,
    start: Instant,
    members: Vec<NodeId>,
) {
    leases.renewed(NodeId::new("a"), start + Duration::from_secs(9));
    leases.follow();
    let following = leases.expired(&members, start + Duration::from_secs(60));
    leases.lead(2, start + Duration::from_secs(20));
    leases.lead(2, start + Duration::from_secs(25));

    assert_eq!(following, Vec::<NodeId>::new());
    assert_eq!(
        leases.expired(&members, start + Duration::from_millis(30_499)),
        Vec::<NodeId>::new()
    );
    assert_eq!(
        leases.expired(&members, start + Duration::from_millis(30_500)),
        members
    );
}

/// A renewal that arrives late does not move the last renewal back.
#[rstest]
fn test_a_late_renewal_does_not_move_the_lease_back(mut leases: LeaderLeases, start: Instant) {
    leases.renewed(NodeId::new("a"), start + Duration::from_secs(5));
    leases.renewed(NodeId::new("a"), start + Duration::from_secs(4));

    assert_eq!(
        leases.removable_from(&NodeId::new("a")),
        Some(start + Duration::from_millis(15_500))
    );
}
