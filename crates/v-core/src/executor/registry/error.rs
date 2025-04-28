use crate::executor::ExecutorError;

/// Error type for `ExecutorsRegistry`
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum ExecutorsRegistryError {
    /// Executor already registered
    #[error("Executor not found: {name}")]
    ExecutorNotFound {
        /// Name of the executor
        name: String,
    },
    /// Executor not found
    #[error("Executor not found: {0}")]
    ExecutorStartError(#[from] ExecutorError),
}
