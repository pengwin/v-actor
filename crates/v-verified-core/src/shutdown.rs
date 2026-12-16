//! Pure Sans-IO runtime shutdown phase orchestrator and task wait tally.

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

/// Ordered phases of `Runtime::shutdown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownPhase {
    /// Initial state before shutdown starts.
    Running,
    /// Gracefully stopping all actors.
    GracefulStopActors,
    /// Gracefully stopping all executors.
    GracefulStopExecutors,
    /// Cancelling the runtime cancellation token.
    CancelRuntime,
    /// Waiting for actors to finish.
    WaitActors,
    /// Waiting for executors to finish.
    WaitExecutors,
    /// Shutdown sequence completed.
    Done,
}

/// Action emitted by [`ShutdownMachine::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownAction {
    /// Execute graceful actor shutdown.
    GracefulStopActors,
    /// Execute graceful executor shutdown.
    GracefulStopExecutors,
    /// Cancel the runtime cancellation handle.
    CancelRuntime,
    /// Wait for actor shutdown completion.
    WaitActors,
    /// Wait for executor shutdown completion.
    WaitExecutors,
    /// Shutdown complete; `failed_phases` counts how many phases had timeouts.
    Finish {
        /// Number of shutdown phases that reported timeouts.
        failed_phases: u8,
    },
}

/// Pure Sans-IO state machine orchestrating `Runtime::shutdown` phases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShutdownMachine {
    /// Current shutdown phase.
    pub phase: ShutdownPhase,
    /// Count of phases that reported failures/timeouts so far.
    pub failed_phases: u8,
}

/// Output of one [`ShutdownMachine::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShutdownStep {
    /// Next machine state.
    pub machine: ShutdownMachine,
    /// Action for the runtime IO driver to execute.
    pub action: ShutdownAction,
}

impl ShutdownMachine {
    /// Creates a new [`ShutdownMachine`] in [`ShutdownPhase::Running`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            phase: ShutdownPhase::Running,
            failed_phases: 0,
        }
    }

    /// Advances to the next shutdown phase, recording whether the previous phase failed.
    #[must_use]
    pub const fn step(self, prev_failed: bool) -> ShutdownStep {
        let next_failed = if prev_failed && self.failed_phases < 4 {
            self.failed_phases + 1
        } else {
            self.failed_phases
        };

        match self.phase {
            ShutdownPhase::Running => ShutdownStep {
                machine: Self {
                    phase: ShutdownPhase::GracefulStopActors,
                    failed_phases: self.failed_phases,
                },
                action: ShutdownAction::GracefulStopActors,
            },
            ShutdownPhase::GracefulStopActors => ShutdownStep {
                machine: Self {
                    phase: ShutdownPhase::GracefulStopExecutors,
                    failed_phases: next_failed,
                },
                action: ShutdownAction::GracefulStopExecutors,
            },
            ShutdownPhase::GracefulStopExecutors => ShutdownStep {
                machine: Self {
                    phase: ShutdownPhase::CancelRuntime,
                    failed_phases: next_failed,
                },
                action: ShutdownAction::CancelRuntime,
            },
            ShutdownPhase::CancelRuntime => ShutdownStep {
                machine: Self {
                    phase: ShutdownPhase::WaitActors,
                    failed_phases: self.failed_phases,
                },
                action: ShutdownAction::WaitActors,
            },
            ShutdownPhase::WaitActors => ShutdownStep {
                machine: Self {
                    phase: ShutdownPhase::WaitExecutors,
                    failed_phases: next_failed,
                },
                action: ShutdownAction::WaitExecutors,
            },
            ShutdownPhase::WaitExecutors => ShutdownStep {
                machine: Self {
                    phase: ShutdownPhase::Done,
                    failed_phases: next_failed,
                },
                action: ShutdownAction::Finish {
                    failed_phases: next_failed,
                },
            },
            ShutdownPhase::Done => ShutdownStep {
                machine: self,
                action: ShutdownAction::Finish {
                    failed_phases: self.failed_phases,
                },
            },
        }
    }
}

impl Default for ShutdownMachine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{ShutdownAction, ShutdownMachine, ShutdownPhase, WaitTally};

    #[test]
    fn test_wait_tally_invariant() {
        let mut tally = WaitTally::new(3);
        tally.record(true);
        tally.record(false);
        tally.record(true);
        // Extra record beyond total is ignored
        tally.record(true);
        assert_eq!(tally.finished, 2);
        assert_eq!(tally.timed_out, 1);
        assert_eq!(tally.finished + tally.timed_out, tally.total);
        assert!(!tally.is_ok());
    }

    #[test]
    fn test_shutdown_machine_strict_order() {
        let s1 = ShutdownMachine::new().step(false);
        assert_eq!(s1.action, ShutdownAction::GracefulStopActors);

        let s2 = s1.machine.step(false);
        assert_eq!(s2.action, ShutdownAction::GracefulStopExecutors);

        let s3 = s2.machine.step(true);
        assert_eq!(s3.action, ShutdownAction::CancelRuntime);

        let s4 = s3.machine.step(false);
        assert_eq!(s4.action, ShutdownAction::WaitActors);

        let s5 = s4.machine.step(false);
        assert_eq!(s5.action, ShutdownAction::WaitExecutors);

        let s6 = s5.machine.step(true);
        assert_eq!(s6.machine.phase, ShutdownPhase::Done);
        assert_eq!(s6.action, ShutdownAction::Finish { failed_phases: 2 });
    }
}
