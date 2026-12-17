use rstest::{fixture, rstest};

use super::{RoundRobin, RoundRobinError};

#[fixture]
fn three_slots() -> Result<RoundRobin, RoundRobinError> {
    RoundRobin::new(3)
}

#[rstest]
fn test_round_robin_empty_rejected() {
    assert_eq!(RoundRobin::new(0), Err(RoundRobinError::EmptySlots));
}

#[rstest]
fn test_round_robin_cycle(three_slots: Result<RoundRobin, RoundRobinError>) {
    let Ok(mut rr) = three_slots else {
        unreachable!("len > 0 must construct Ok");
    };
    let nodes = [10, 20, 30];

    assert_eq!(rr.pick_from_slice(&nodes), Some(10));
    assert_eq!(rr.pick_from_slice(&nodes), Some(20));
    assert_eq!(rr.pick_from_slice(&nodes), Some(30));
    assert_eq!(rr.pick_from_slice(&nodes), Some(10));
}
