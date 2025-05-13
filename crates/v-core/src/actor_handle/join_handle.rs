use std::{marker::PhantomData, time::Duration};

use v_async_runtime::{AsyncRuntime, LocalTaskHandle, LocalTaskHandleError};

use crate::{actor_runner::ActorRunnerError, context::WeakContext, DefaultRuntime};

use v_async_runtime::RuntimeLocalTaskHandle;

type JoinHandle<R> = RuntimeLocalTaskHandle<R, Result<(), ActorRunnerError>>;

/// Wrapper for actor task Join handle
pub struct ActorTaskJoinHandle<R: AsyncRuntime> {
    _r: PhantomData<fn(R) -> R>,
    handle: Option<JoinHandle<R>>,
}

impl<R: AsyncRuntime> ActorTaskJoinHandle<R> {
    /// Creates a new `ActorTaskJoinHandle`.
    pub(crate) fn new(join_handle: JoinHandle<R>) -> Self {
        Self {
            _r: PhantomData,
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
        let mut attempts = wait_duration.as_micros() / poll_interval.as_micros();
        loop {
            // at least one wait, because is_finished() can return `true` after thread start
            DefaultRuntime::sleep(poll_interval).await;
            if self.is_finished() {
                return true;
            }
            if attempts == 0 {
                return false;
            }
            attempts -= 1;
        }
    }

    /// Wait for the actor task to finish. Polls status every `poll_interval`.
    ///
    /// # Returns
    ///
    /// * true - finished
    /// * false - not finished
    pub async fn wait_for_finish_with_ctx(&self, ctx: &WeakContext<R>) -> bool {
        let Some(ctx) = ctx.upgrade() else {
            return true;
        };

        let poll_interval = Duration::from_millis(5);
        let timeout = ctx.runtime_context().config().actor_shutdown_timeout;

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
