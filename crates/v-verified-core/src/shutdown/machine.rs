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
