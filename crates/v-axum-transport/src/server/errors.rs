use v_core::{registry::ActorActivationError, virtual_actor::ActorAddressError};

/// The error type for the actor runtime.
#[derive(serde::Serialize, serde::Deserialize, Debug, thiserror::Error)]
pub enum ActorRuntimeError {
    /// Actor activation error.
    #[error("Actor activation error {0}")]
    ActorActivationError(#[from] ActorActivationError),
    /// Actor address error.
    #[error("Actor address error {0}")]
    ActorAddressError(#[from] ActorAddressError),
}
