/// Accounting counter for waiting on a batch of tasks with a timeout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaitTally {
    /// Number of tasks that finished successfully.
    pub finished: usize,
    /// Number of tasks that timed out.
    pub timed_out: usize,
    /// Total number of tasks tracked.
    pub total: usize,
}

impl WaitTally {
    /// Creates a fresh tally for `total` tasks.
    #[must_use]
    pub const fn new(total: usize) -> Self {
        Self {
            finished: 0,
            timed_out: 0,
            total,
        }
    }

    /// Creates a tally where all `total` tasks timed out.
    #[must_use]
    pub const fn all_timed_out(total: usize) -> Self {
        Self {
            finished: 0,
            timed_out: total,
            total,
        }
    }

    /// Records the outcome of one task, bounded by `self.total` to prevent overflow.
    pub const fn record(&mut self, succeeded: bool) {
        if self.finished <= self.total && self.timed_out < self.total - self.finished {
            if succeeded {
                self.finished += 1;
            } else {
                self.timed_out += 1;
            }
        }
    }

    /// Returns `true` if no tasks timed out.
    #[must_use]
    pub const fn is_ok(&self) -> bool {
        self.timed_out == 0
    }
}
