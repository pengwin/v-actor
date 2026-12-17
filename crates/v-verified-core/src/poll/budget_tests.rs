use rstest::{fixture, rstest};

use super::{PollBudget, PollDecision};

#[fixture]
fn zero_interval_budget() -> PollBudget {
    PollBudget::new(1000, 0)
}

#[fixture]
fn two_attempt_budget() -> PollBudget {
    PollBudget::new(25, 10)
}

#[rstest]
fn test_zero_interval_does_not_panic(mut zero_interval_budget: PollBudget) {
    assert_eq!(zero_interval_budget.remaining_attempts, 0);
    assert_eq!(zero_interval_budget.on_check(false), PollDecision::TimedOut);
    assert_eq!(zero_interval_budget.on_check(true), PollDecision::Finished);
}

#[rstest]
fn test_bounded_countdown(mut two_attempt_budget: PollBudget) {
    assert_eq!(two_attempt_budget.remaining_attempts, 2);
    assert_eq!(two_attempt_budget.on_check(false), PollDecision::Continue);
    assert_eq!(two_attempt_budget.on_check(false), PollDecision::Continue);
    assert_eq!(two_attempt_budget.on_check(false), PollDecision::TimedOut);
}
