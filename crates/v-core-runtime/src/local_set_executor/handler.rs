use super::error::LocalTaskHandleError;

/// Task handle abstraction for local tasks.
pub trait LocalTaskHandle<T>: Send + Sync {
    /// Checks if the task is finished.
    fn is_finished(&self) -> bool;

    /// Joins the task and returns the result.
    fn join(self) -> impl Future<Output = Result<T, LocalTaskHandleError>> + Send;
}
