use rstest::{fixture, rstest};

use super::WaitTally;

#[fixture]
fn tally_of_three() -> WaitTally {
    WaitTally::new(3)
}

#[rstest]
fn test_wait_tally_invariant(mut tally_of_three: WaitTally) {
    tally_of_three.record(true);
    tally_of_three.record(false);
    tally_of_three.record(true);
    // Extra record beyond total is ignored
    tally_of_three.record(true);

    assert_eq!(tally_of_three.finished, 2);
    assert_eq!(tally_of_three.timed_out, 1);
    assert_eq!(
        tally_of_three.finished + tally_of_three.timed_out,
        tally_of_three.total
    );
    assert!(!tally_of_three.is_ok());
}
