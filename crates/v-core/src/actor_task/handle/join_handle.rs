use std::time::Duration;

use v_async_runtime::{AsyncRuntime, LocalTaskHandle, LocalTaskHandleError};

use crate::{
    DefaultRuntime, actor_task::ActorRunnerError, context::ActorRef, virtual_actor::VirtualActor,
};

use v_async_runtime::RuntimeLocalTaskHandle;

type JoinHandle = RuntimeLocalTaskHandle<DefaultRuntime, Result<(), ActorRunnerError>>;

/// Wrapper for actor task Join handle
pub struct ActorTaskJoinHandle {
    handle: Option<JoinHandle>,
}

impl ActorTaskJoinHandle {
    /// Creates a new `ActorTaskJoinHandle`.
    pub(crate) fn new(join_handle: JoinHandle) -> Self {
        Self {
            handle: Some(join_handle),
        }
    }

    /// Returns true if the executor has finished.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.handle
            .as_ref()
            .is_none_or(LocalTaskHandle::is_finished)
    }

    /// Wait for the actor task to finish. Polls status every `poll_interval`.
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

    /// Wait for the actor task to finish. Polls status every `poll_interval`.
    ///
    /// # Returns
    ///
    /// * true - finished
    /// * false - not finished
    pub async fn wait_for_finish_with_ctx<A: VirtualActor>(&self, ctx: &ActorRef<A>) -> bool {
        let Some(runtime_ref) = ctx.runtime_ref() else {
            return true;
        };

        let poll_interval = Duration::from_millis(5);
        let timeout = runtime_ref.actor_shutdown_timeout();

        self.wait_for_finish(poll_interval, timeout).await
    }

    /// Wait for the actor task to finish.
    ///
    /// # Returns
    ///
    /// * `None` if timeout exceeded and thread is still running
    /// * Some(res) if handle was joined
    pub async fn wait(&mut self, wait_timeout: Duration) -> Option<Result<(), ActorRunnerError>> {
        DefaultRuntime::sleep(wait_timeout).await;
        if self.is_finished() {
            self.join().await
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
    pub async fn join(&mut self) -> Option<Result<(), ActorRunnerError>> {
        let handle = self.handle.take()?;

        match handle.join().await {
            Ok(res) => Some(res),
            Err(err) => Some(Err(Self::map_join_error(err))),
        }
    }

    fn map_join_error(join_err: LocalTaskHandleError) -> ActorRunnerError {
        match join_err {
            LocalTaskHandleError::JoinError(err) => ActorRunnerError::ActorTaskJoinError(err),
            LocalTaskHandleError::Panic(panic_err) => ActorRunnerError::from(&panic_err),
        }
    }
}
