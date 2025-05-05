use v_async_runtime::AsyncRuntime;

use crate::message::{FromMessage, Message, MessageName, ResponderError};
use crate::utils::ErrWithData;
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

impl MessageSendError {
    pub(crate) fn map_with_data<R, A, M>(
        e: ErrWithData<A::Envelope<R>, Self>,
    ) -> ErrWithData<M, Self>
    where
        R: AsyncRuntime,
        A: VirtualActor,
        M: Message,
        A::Envelope<R>: FromMessage<R, M>,
    {
        let msg = e
            .data
            .map(|e| e.try_into().ok())
            .and_then(|e| e.map(|(msg, _)| msg));
        ErrWithData::new(e.error, msg)
    }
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
    /// Message is not supported by actor
    #[error("Message is not supported by actor [{message}] Actor[{actor}] id:`{actor_id}`")]
    MessageNotSupported {
        /// Actor name
        actor: String,
        /// Message name
        message: String,
        /// Actor id
        actor_id: String,
    },
}

impl ActorAddressError {
    /// Creates a new actor address error from a message send error
    pub fn from_send_err<A: VirtualActor>(
        actor_id: &A::Id,
        message_name: &MessageName,
        error: MessageSendError,
    ) -> Self {
        Self::SendError {
            actor: A::name().to_string(),
            message: message_name.to_string(),
            actor_id: format!("{actor_id:?}"),
            error,
        }
    }

    /// Creates a new actor address error from a remote send error
    pub fn from_remote_send_err<A: VirtualActor>(
        actor_id: &A::Id,
        message_name: &MessageName,
        error: String,
    ) -> Self {
        Self::RemoteSendError {
            actor: A::name().to_string(),
            message: message_name.to_string(),
            actor_id: format!("{actor_id:?}"),
            error,
        }
    }

    /// Creates a new actor address error from an activation error
    pub fn from_activation_err<A: VirtualActor>(
        actor_id: &A::Id,
        message_name: &MessageName,
        error: ActorActivationError,
    ) -> Self {
        Self::ActorActivationError {
            actor: A::name().to_string(),
            message: message_name.to_string(),
            actor_id: format!("{actor_id:?}"),
            error,
        }
    }

    /// Creates [`MessageNotSupported`] error
    pub fn from_not_supported<A: VirtualActor>(
        actor_id: &A::Id,
        message_name: &MessageName,
    ) -> Self {
        Self::MessageNotSupported {
            actor: A::name().to_string(),
            message: message_name.to_string(),
            actor_id: format!("{actor_id:?}"),
        }
    }

    /// Creates a new actor address error from a responder error
    pub fn from_responder_error<A: VirtualActor, M: Message>(
        id: &A::Id,
        err: ResponderError,
    ) -> Self {
        let processing_err = MessageProcessingError::from(err);
        let send_err = MessageSendError::from(processing_err);
        Self::SendError {
            actor: A::name().to_string(),
            message: M::name().to_string(),
            actor_id: format!("{id:?}"),
            error: send_err,
        }
    }

    /// Creates a new actor address error from a promise error
    pub fn from_promise_error<A: VirtualActor, M: Message>(id: &A::Id, err: PromiseError) -> Self {
        let responder_err = ResponderError::from(err);
        Self::from_responder_error::<A, M>(id, responder_err)
    }

    /// Creates a new actor address error from a message processing error
    pub fn from_message_processing_error<A: VirtualActor, M: Message>(
        id: &A::Id,
        err: MessageProcessingError,
    ) -> Self {
        let send_error = MessageSendError::from(err);
        Self::from_send_err::<A>(id, &M::name(), send_error)
    }

    /// Converts a message send error for a dropped actor handle
    pub fn handle_dropped<A: VirtualActor>(actor_id: &A::Id, message_name: &MessageName) -> Self {
        Self::ActorHandleDropped {
            actor: A::name().to_string(),
            message: message_name.to_string(),
            actor_id: format!("{actor_id:?}"),
        }
    }
}
