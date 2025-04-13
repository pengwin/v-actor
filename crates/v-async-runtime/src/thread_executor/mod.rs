mod error;

use std::thread::JoinHandle;

use futures_lite::future::BoxedLocal;

pub use self::error::ThreadExecutorError;

/// A trait for thread executors to run async runtime and given future on it.
pub trait ThreadExecutor: Send + Sync {
    /// Starts a thread, async runtime and runs the given future on it.
    ///
    /// # Errors
    ///
    /// - `ThreadExecutorError::ThreadStartError` if the thread cannot be started.
    /// - `ThreadExecutorError::UnderlyingRuntimeError` error from the underlying runtime.
    fn start<T, F>(
        self,
        f: F,
    ) -> Result<JoinHandle<Result<T, ThreadExecutorError>>, ThreadExecutorError>
    where
        T: Send + Sync + 'static,
        F: FnOnce() -> BoxedLocal<T> + Send + 'static;
}
