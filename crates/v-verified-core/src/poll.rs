//! Pure Sans-IO polling budget state machine.

/// Decision returned by [`PollBudget::on_check`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PollDecision {
    /// Target has finished; exit the polling loop with `true`.
    Finished,
    /// Target has not finished yet and budget remains; sleep and poll again.
    Continue,
    /// Polling budget exhausted; exit the polling loop with `false`.
    TimedOut,
}

/// Bounded polling budget preventing division-by-zero panics and infinite loops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PollBudget {
    /// Number of remaining retries after the current check.
    pub remaining_attempts: u64,
}

impl PollBudget {
    /// Creates a new [`PollBudget`] from total wait duration and poll interval (in microseconds).
    ///
    /// Never panics even when `interval_us == 0` (returns `remaining_attempts = 0`).
    #[must_use]
    #[allow(clippy::manual_checked_ops)]
    pub const fn new(wait_us: u64, interval_us: u64) -> Self {
        if interval_us == 0 {
            Self {
                remaining_attempts: 0,
            }
        } else {
            Self {
                remaining_attempts: wait_us / interval_us,
            }
        }
    }

    /// Evaluates one polling check result and advances the remaining budget.
    pub const fn on_check(&mut self, is_finished: bool) -> PollDecision {
        if is_finished {
            return PollDecision::Finished;
        }
        if self.remaining_attempts == 0 {
            return PollDecision::TimedOut;
        }
        self.remaining_attempts -= 1;
        PollDecision::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::{PollBudget, PollDecision};

    #[test]
    fn test_zero_interval_does_not_panic() {
        let mut budget = PollBudget::new(1000, 0);
        assert_eq!(budget.remaining_attempts, 0);
        assert_eq!(budget.on_check(false), PollDecision::TimedOut);
        assert_eq!(budget.on_check(true), PollDecision::Finished);
    }

    #[test]
    fn test_bounded_countdown() {
        let mut budget = PollBudget::new(25, 10);
        assert_eq!(budget.remaining_attempts, 2);
        assert_eq!(budget.on_check(false), PollDecision::Continue);
        assert_eq!(budget.on_check(false), PollDecision::Continue);
        assert_eq!(budget.on_check(false), PollDecision::TimedOut);
    }
}
