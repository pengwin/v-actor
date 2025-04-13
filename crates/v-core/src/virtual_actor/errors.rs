use crate::{mailbox::MailboxSenderError, message::MessageProcessingError, utils::PromiseError};

use crate::registry::ActorActivationError;

/// Message send error
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum MessageSendError {
    /// Empty handle
    #[error("Empty handle")]
    EmptyHandle,
    /// Mailbox send error
    #[error("Mailbox send error: {0}")]
    MailboxSendError(#[from] MailboxSenderError),
    /// Message receiver error
    #[error("Response receive error: {0}")]
    ResponsePromiseError(#[from] PromiseError),
    /// Message receiver error
    #[error("Actor was not able to process message: {0}")]
    MessageProcessingError(#[from] MessageProcessingError),
}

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
