use std::any::Any;

use v_async_runtime::ThreadExecutorError;

use crate::{
    actor_runner::ActorRunnerError,
    utils::{PromiseError, unwrap_panic_message},
};

/// Executor error type.
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum ExecutorError {
    /// Error starting a thread.
    #[error("Runtime was dropped")]
    RuntimeIsDropped,
    /// Error starting a thread.
    #[error("Thread start error: {0}")]
    ThreadExecutorError(#[from] ThreadExecutorError),
    /// Callback send error.
    #[error("Callback send error: {0}")]
    CallbackSendError(#[from] PromiseError),
    /// Callback send error.
    #[error("ExecutorPanic: {0}")]
    ExecutorPanic(String),
    /// Callback send error.
    #[error("Spawner actor execution: {0}")]
    SpawnerActorError(#[from] ActorRunnerError),
    /// Actor mailbox wait timeout
    #[error("Actor mailbox wait timeout")]
    ActorMailboxWaitTimeout,
    /// Executor finished with errors
    #[error("Executor finished with errors")]
    ExecutorThreadFinishedWithoutErrors,
    /// Executor other error
    #[error("Executor error: {0}")]
    OtherError(String),
}

impl From<&Box<dyn Any + Send>> for ExecutorError {
    fn from(panic_err: &Box<dyn Any + Send>) -> Self {
        Self::executor_panic_error(panic_err)
    }
}

impl ExecutorError {
    /// Creates a new `ExecutorError` from panic arguments
    #[must_use]
    pub fn executor_panic_error(panic_args: &Box<dyn Any + Send>) -> Self {
        Self::ExecutorPanic(unwrap_panic_message(panic_args))
    }
}
