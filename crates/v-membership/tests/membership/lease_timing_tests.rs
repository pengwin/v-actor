//! The timing inequality of leases, over clocks that run at different rates: a node stops
//! acting strictly before the leader may remove it, whether the leader granted its last renewal
//! or took over after it.

use std::time::Instant;

use proptest::prelude::*;
use v_core::cluster::{Lease, LeaseSettings, NodeId};
use v_membership::LeaderLeases;

use super::clocks::{Clock, MAX_RATE_PPM};

proptest! {
    #[test]
    fn prop_a_node_stops_acting_before_the_leader_may_remove_it(
        sent in 0..10_000_000_u64,
        delay in prop_oneof![Just(0_u64), 0..2_000_000_u64],
        takeover in proptest::option::of(1..20_000_000_u64),
        // The extremes are where the inequality is tightest: a slow node and a fast leader.
        node_rate in prop_oneof![Just(-MAX_RATE_PPM), -MAX_RATE_PPM..=MAX_RATE_PPM],
        leader_rate in prop_oneof![Just(MAX_RATE_PPM), -MAX_RATE_PPM..=MAX_RATE_PPM],
    ) {
        let settings = LeaseSettings::DEFAULT;
        let base = Instant::now();
        let node_clock = Clock { base, rate_ppm: node_rate };
        let leader_clock = Clock { base, rate_ppm: leader_rate };
        let node = NodeId::new("node");
        let mut leases = LeaderLeases::new(settings);
        leases.lead(1, leader_clock.at(0));
        leases.renewed(node.clone(), leader_clock.at(sent + delay));
        if let Some(after) = takeover {
            // A successor takes over only after the renewal was sent: the leader that granted
            // it confirmed its leadership with a quorum after it received the request.
            leases.lead(2, leader_clock.at(sent + after));
        }
        let lease = Lease::new();
        lease.hold(1, node_clock.at(sent) + settings.acting());

        let fenced = lease.deadline().map(|deadline| node_clock.real(deadline));
        let removed = leases.removable_from(&node).map(|from| leader_clock.real(from));
        prop_assert!(fenced.is_some() && removed.is_some());
        prop_assert!(fenced < removed, "fenced at {fenced:?}, removable at {removed:?}");
    }
}
