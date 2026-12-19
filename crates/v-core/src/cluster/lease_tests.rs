use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use rstest::{fixture, rstest};

use super::{Lease, LeaseSettings, LeaseState};

#[fixture]
fn lease() -> Lease {
    Lease::new()
}

#[fixture]
fn now() -> Instant {
    Instant::now()
}

#[fixture]
fn fences() -> Arc<AtomicUsize> {
    Arc::new(AtomicUsize::new(0))
}

/// A held lease lets the node act until its deadline, and not from then on.
#[rstest]
fn test_a_lease_is_held_until_its_deadline(lease: Lease, now: Instant) {
    let before = lease.is_held_at(now);
    lease.hold(1, now + Duration::from_secs(1));

    assert!(!before);
    assert_eq!(lease.state(), LeaseState::Held { incarnation: 1 });
    assert!(lease.is_held_at(now + Duration::from_millis(999)));
    assert!(!lease.is_held_at(now + Duration::from_secs(1)));
}

/// A late answer to an earlier renewal does not shorten the lease of the same incarnation; a
/// new incarnation starts with its own deadline.
#[rstest]
fn test_an_earlier_deadline_does_not_shorten_the_lease(lease: Lease, now: Instant) {
    lease.hold(1, now + Duration::from_secs(2));
    lease.hold(1, now + Duration::from_secs(1));
    let kept = lease.deadline();
    lease.hold(2, now + Duration::from_secs(1));

    assert_eq!(kept, Some(now + Duration::from_secs(2)));
    assert_eq!(lease.deadline(), Some(now + Duration::from_secs(1)));
}

/// Fencing ends the lease at once and runs every hook once; a lease that is not held is not
/// fenced again.
#[rstest]
fn test_fencing_ends_the_lease_and_runs_the_hooks(
    lease: Lease,
    now: Instant,
    fences: Arc<AtomicUsize>,
) {
    let counted = Arc::clone(&fences);
    lease.on_fence(Box::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    }));
    lease.hold(3, now + Duration::from_secs(5));

    assert_eq!(lease.fence(), Some(3));
    assert_eq!(lease.fence(), None);
    assert_eq!(lease.state(), LeaseState::Fenced { incarnation: 3 });
    assert!(!lease.is_held_at(now));
    assert_eq!(fences.load(Ordering::SeqCst), 1);
}

/// A node acts for the lease less the drift, and the leader removes it after the lease plus
/// the drift.
#[rstest]
fn test_the_node_stops_acting_before_the_leader_may_remove_it() {
    let settings = LeaseSettings::DEFAULT;

    assert_eq!(settings.acting(), Duration::from_millis(9_500));
    assert_eq!(settings.removal_after(), Duration::from_millis(10_500));
}

/// Settings that leave no time for two renewals before the node stops acting are refused.
#[rstest]
#[case::valid(1_000, 100, 300, true)]
#[case::renewing_too_rarely(1_000, 100, 400, false)]
#[case::drift_eats_the_lease(1_000, 500, 100, false)]
#[case::never_renewing(1_000, 100, 0, false)]
fn test_lease_settings_leave_time_to_renew(
    #[case] duration: u64,
    #[case] drift: u64,
    #[case] renew: u64,
    #[case] valid: bool,
) {
    assert_eq!(
        LeaseSettings::new(
            Duration::from_millis(duration),
            Duration::from_millis(drift),
            Duration::from_millis(renew),
        )
        .is_ok(),
        valid
    );
}
