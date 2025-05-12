use crate::{
    executor::{ActorSpawnError, registry::ExecutorsRegistryError},
    virtual_actor::ActorName,
};

/// Actor activator error
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum ActorActivationError {
    /// Executor stopped
    #[error("Executor stopped")]
    ExecutorStopped,
    /// Executor registry error
    #[error("Executor registry error: {0}")]
    ExecutorError(#[from] ExecutorsRegistryError),
    /// Actor spawn error
    #[error("Actor spawn error: {0}")]
    ActorSpawnError(#[from] ActorSpawnError),
    /// Actor not found in registry
    #[error("Actor `{0}` not found in registry")]
    ActorNotFound(ActorName),
    /// Actor activator cast error
    #[error("Unable to cast activator `{activator_type}` to target type `{target_type}`")]
    ActivatorCastError {
        /// Type in the actor activator
        activator_type: ActorName,
        /// Target actor type
        target_type: ActorName,
    },
    /// Remote activator error
    #[error("Remote actor activation error: {0}")]
    RemoteActorActivationError(String),
    /// Actor registry is dropped
    #[error("Registry is dropped")]
    RegistryIsDropped,
}
