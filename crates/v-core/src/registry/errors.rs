use crate::executor::ActorSpawnError;

/// Actor activator error
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum ActorActivationError {
    /// Executor handle dropped
    #[error("Executor handle dropped")]
    ExecutorHandleDropped,
    /// Actor spawn error
    #[error("Actor spawn error: {0}")]
    ActorSpawnError(#[from] ActorSpawnError),
    /// Actor not found in registry
    #[error("Actor `{0}` not found in registry")]
    ActorNotFound(String),
    /// Actor activator cast error
    #[error("Unable to cast activator `{activator_type}` to target type `{target_type}`")]
    ActivatorCastError {
        /// Type in the actor activator
        activator_type: String,
        /// Target actor type
        target_type: String,
    },
}
