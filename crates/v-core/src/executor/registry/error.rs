use crate::executor::{ExecutorError, ExecutorName};

/// Error type for `ExecutorsRegistry`
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum ExecutorsRegistryError {
    /// Executor already registered
    #[error("Executor not found: {name}")]
    ExecutorNotFound {
        /// Name of the executor
        name: ExecutorName,
    },
    /// Executor not found
    #[error("Executor not found: {0}")]
    ExecutorStartError(#[from] ExecutorError),
    /// Executor registry is dropped
    #[error("Executor registry is dropped")]
    RegistryIsDropped,
}
