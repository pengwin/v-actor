use std::any::Any;

/// Error from task handle
#[derive(Debug, thiserror::Error)]
pub enum LocalTaskHandleError {
    /// Underlying runtime error
    #[error("Task panic")]
    Panic(Box<dyn Any + Send>),
    /// Underlying runtime error
    #[error("Task join error `{0}`")]
    JoinError(String),
}
