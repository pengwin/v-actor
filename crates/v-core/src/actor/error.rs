use crate::registry::ActorActivationError;
use crate::virtual_actor::MessageSendError;

/// Message Send error
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum ActorAddressError {
    /// Message send error
    #[error("Unable to send message [{message}] Actor[{actor}] id:`{actor_id}` error: {error}")]
    SendError {
        /// Actor name
        actor: String,
        /// Message name
        message: String,
        /// Actor id
        actor_id: String,
        /// Error
        error: MessageSendError,
    },
    /// Actor handle was dropped
    #[error(
        "Unable to send message [{message}] Actor[{actor}] id:`{actor_id}` handle was unexpectedly dropped"
    )]
    ActorHandleDropped {
        /// Actor name
        actor: String,
        /// Message name
        message: String,
        /// Actor id
        actor_id: String,
    },
    /// Actor activation error
    #[error(
        "Unable to send message [{message}] Actor[{actor}] id:`{actor_id}` activation error: {error}"
    )]
    ActorActivationError {
        /// Actor name
        actor: String,
        /// Message name
        message: String,
        /// Actor id
        actor_id: String,
        /// Error
        error: ActorActivationError,
    },
}
