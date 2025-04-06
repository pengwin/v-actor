use crate::registry::ActorActivationError;
use crate::virtual_actor::MessageSendError;

/// Message Send error
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum ActorAddressError {
    /// Message send error
    #[error("Message send error: {0}")]
    SendError(#[from] MessageSendError),
    /// Actor handle was dropped
    #[error("Actor handle was unexpectedly dropped")]
    ActorHandleDropped,
    /// Actor activation error
    #[error("Actor activation error: {0}")]
    ActorActivationError(#[from] ActorActivationError),
}
