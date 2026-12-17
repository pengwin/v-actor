use rstest::rstest;

use super::mailbox_capacity;

#[rstest]
#[case(0, 1)]
#[case(1, 1)]
#[case(64, 64)]
fn test_mailbox_capacity_clamps_zero(#[case] requested: usize, #[case] expected: usize) {
    assert_eq!(mailbox_capacity(requested), expected);
}
