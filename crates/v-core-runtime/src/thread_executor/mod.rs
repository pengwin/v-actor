mod error;

use std::thread::JoinHandle;

pub use self::error::ThreadExecutorError;

/// A trait for thread executors that runs thread to handle tasks.
pub trait ThreadExecutor: Send {
    /// Starts a thread.
    /// 
    /// # Errors
    /// 
    /// - `ThreadExecutorError::ThreadStartError` if the thread cannot be started.
    /// - `ThreadExecutorError::UnderlyingRuntimeError` error from the underlying runtime.
    fn start<T, S>(self, f: S) -> Result<JoinHandle<Result<T, ThreadExecutorError>>, ThreadExecutorError>
    where
        T: Send + 'static,
        S: AsyncFnOnce() -> T + 'static + Send;
}
