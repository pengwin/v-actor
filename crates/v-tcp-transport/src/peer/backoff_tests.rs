use std::time::Duration;

use rstest::rstest;

use super::{BACKOFF_MAX, INCOMPATIBLE_RETRY, backoff};

/// Without jitter (the middle seed gives exactly the base) the pause doubles up to the cap.
#[rstest]
#[case(1, 10)]
#[case(2, 20)]
#[case(3, 40)]
#[case(8, 1280)]
#[case(9, 2000)]
#[case(40, 2000)]
fn test_backoff_doubles_up_to_the_cap(#[case] failures: u32, #[case] millis: u64) {
    assert_eq!(backoff(failures, false, 256), Duration::from_millis(millis));
}

/// Jitter keeps the pause between 75% and 125% of the base.
#[rstest]
#[case(0)]
#[case(512)]
#[case(u64::MAX)]
#[case(0x9e37_79b9_7f4a_7c15)]
fn test_jitter_stays_within_a_quarter(#[case] seed: u64) {
    let pause = backoff(9, false, seed);
    assert!(pause >= BACKOFF_MAX * 3 / 4, "{pause:?}");
    assert!(pause <= BACKOFF_MAX * 5 / 4, "{pause:?}");
}

#[rstest]
#[case(1)]
#[case(30)]
fn test_an_incompatible_peer_waits_the_longest(#[case] failures: u32) {
    assert_eq!(backoff(failures, true, 256), INCOMPATIBLE_RETRY);
}
