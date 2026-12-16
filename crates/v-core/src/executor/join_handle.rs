use std::{thread::JoinHandle, time::Duration};

use v_async_runtime::{AsyncRuntime, ThreadExecutorError};

use crate::DefaultRuntime;

use super::ExecutorError;

type TaskResult = Result<(), ExecutorError>;

type RuntimeJoinHandle = JoinHandle<Result<TaskResult, ThreadExecutorError>>;

/// Wrapper for thread Join handle
pub struct ExecutorJoinHandle {
    handle: Option<RuntimeJoinHandle>,
}

impl ExecutorJoinHandle {
    /// Creates a new `ExecutorJoinHandle`.
    pub(crate) fn new(join_handle: RuntimeJoinHandle) -> Self {
        Self {
            handle: Some(join_handle),
        }
    }

    /// Returns true if the executor has finished.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.handle.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Wait for the executor to finish.
    ///
    /// # Returns
    ///
    /// * `None` if timeout exceeded and thread is still running
    /// * Some(res) if handle was joined
    pub async fn wait(&mut self, wait_timeout: Duration) -> Option<Result<(), ExecutorError>> {
        DefaultRuntime::sleep(wait_timeout).await;
        if self.is_finished() {
            self.join()
        } else {
            None
        }
    }

    /// Joins the executor thread and returns the result of its execution.
    /// This method will block the current thread until the executor thread has finished.
    ///
    /// # Returns
    ///
    /// * `None` if handle was joined
    /// * Some(res) if handle was joined
    pub fn join(&mut self) -> Option<Result<(), ExecutorError>> {
        let handle = self.handle.take()?;
        Some(Self::join_handle(handle))
    }

    /// Waits for the executor to finish. Polls status every `poll_interval`.
    ///
    /// # Returns
    ///
    /// * true - finished
    /// * false - not finished
    pub async fn wait_for_finish(&self, poll_interval: Duration, wait_duration: Duration) -> bool {
        let wait_us = u64::try_from(wait_duration.as_micros()).unwrap_or(u64::MAX);
        let interval_us = u64::try_from(poll_interval.as_micros()).unwrap_or(u64::MAX);
        let mut budget = v_verified_core::poll::PollBudget::new(wait_us, interval_us);
        loop {
            // at least one wait, because is_finished() can return `true` after thread start
            DefaultRuntime::sleep(poll_interval).await;
            match budget.on_check(self.is_finished()) {
                v_verified_core::poll::PollDecision::Finished => return true,
                v_verified_core::poll::PollDecision::TimedOut => return false,
                v_verified_core::poll::PollDecision::Continue => {}
            }
        }
    }

    fn join_handle(join_handle: RuntimeJoinHandle) -> Result<(), ExecutorError> {
        let res = join_handle
            .join()
            .map_err(|panic_args| ExecutorError::from(&panic_args))?;
        res.map_err(ExecutorError::ThreadExecutorError)?
    }
}
