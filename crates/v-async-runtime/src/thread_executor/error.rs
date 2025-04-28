use std::error::Error;

/// Error type for the thread executor.
#[derive(Debug, Clone, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum ThreadExecutorError {
    /// Error starting a thread.
    #[error("Thread start error: [{kind}] {error}")]
    ThreadStartError {
        /// The kind of the IO error
        kind: String,
        /// The error message
        error: String,
    },
    /// Error from underlying execution runtime which uses executor.
    #[error("Underlying runtime error: {0}")]
    UnderlyingRuntimeError(String),
}

impl ThreadExecutorError {
    /// Creates a new `ThreadExecutorError` from an IO error.
    #[must_use]
    pub fn thread_start_error(io_error: &std::io::Error) -> Self {
        Self::ThreadStartError {
            kind: io_error.kind().to_string(),
            error: format!("{io_error:?}"),
        }
    }

    /// Creates a new `ThreadExecutorError` from any error implementing the [`std::error::Error`] trait.
    #[must_use]
    pub fn underlying_error<E: Error>(err: E) -> Self {
        Self::UnderlyingRuntimeError(format!("{err:?}"))
    }
}
