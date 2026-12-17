use rstest::rstest;

use super::step_index;

#[rstest]
#[case(0, 0, None)]
#[case(0, 3, Some(1))]
#[case(1, 3, Some(2))]
#[case(2, 3, Some(0))]
#[case(3, 3, Some(0))]
#[case(usize::MAX, 3, Some(0))]
fn test_step_index(#[case] current: usize, #[case] len: usize, #[case] expected: Option<usize>) {
    assert_eq!(step_index(current, len), expected);
}
