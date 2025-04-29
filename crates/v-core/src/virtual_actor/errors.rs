use crate::message::Message;
use crate::{mailbox::MailboxSenderError, message::MessageProcessingError, utils::PromiseError};

use crate::registry::ActorActivationError;

use super::VirtualActor;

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
    /// Send error message
    #[error(
        "Unable to send message to remote server [{message}] Actor[{actor}] id:`{actor_id}` error: {error}"
    )]
    RemoteSendError {
        /// Actor name
        actor: String,
        /// Message name
        message: String,
        /// Actor id
        actor_id: String,
        /// Error
        error: String,
    },
}

impl ActorAddressError {
    /// Creates a new actor address error from a message send error
    pub fn from_send_err<A: VirtualActor, M: Message>(
        actor_id: &A::Id,
        error: MessageSendError,
    ) -> Self {
        Self::SendError {
            actor: A::name().to_string(),
            message: M::name().to_string(),
            actor_id: format!("{actor_id:?}"),
            error,
        }
    }

    /// Creates a new actor address error from an activation error
    pub fn from_activation_err<A: VirtualActor, M: Message>(
        actor_id: &A::Id,
        error: ActorActivationError,
    ) -> Self {
        Self::ActorActivationError {
            actor: A::name().to_string(),
            message: M::name().to_string(),
            actor_id: format!("{actor_id:?}"),
            error,
        }
    }

    /// Converts a message send error for a dropped actor handle
    pub fn handle_dropped<A: VirtualActor, M: Message>(actor_id: &A::Id) -> Self {
        Self::ActorHandleDropped {
            actor: A::name().to_string(),
            message: M::name().to_string(),
            actor_id: format!("{actor_id:?}"),
        }
    }
}
