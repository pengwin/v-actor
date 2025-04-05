mod error;

use std::thread::JoinHandle;

pub use self::error::ThreadExecutorError;

/// A trait for thread executors to run async runtime and given future on it.
pub trait ThreadExecutor: Send {
    /// Starts a thread, async runtime and runs the given future on it.
    ///
    /// # Errors
    ///
    /// - `ThreadExecutorError::ThreadStartError` if the thread cannot be started.
    /// - `ThreadExecutorError::UnderlyingRuntimeError` error from the underlying runtime.
    fn start<T, S>(
        self,
        f: S,
    ) -> impl Future<Output = Result<JoinHandle<Result<T, ThreadExecutorError>>, ThreadExecutorError>>
    where
        T: Send + 'static,
        S: AsyncFnOnce() -> T + 'static + Send;
}
