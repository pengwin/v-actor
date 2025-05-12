use v_async_runtime::AsyncRuntime;

use crate::context::MessageContext;
use crate::message::{FromMessage, Message, MessageName, ResponderError};
use crate::utils::ErrWithData;
use crate::{mailbox::MailboxSenderError, message::MessageProcessingError, utils::PromiseError};

use crate::registry::ActorActivationError;

use super::{ActorName, VirtualActor};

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
    ) -> ErrWithData<MessageContext<R, M>, Self>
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

/// Inner error for actor address
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum ActorAddressInnerError {
    /// Message send error
    #[error("Unable to send message. Error: {0}")]
    SendError(#[from] MessageSendError),
    /// Actor handle was dropped
    #[error("Actor handle was unexpectedly dropped")]
    ActorHandleDropped,
    /// Actor activation error
    #[error("Actor activation error: {0}")]
    ActorActivationError(#[from] ActorActivationError),
    /// Send error message
    #[error("Unable to send message to remote server. Error: {0}")]
    RemoteSendError(String),
    /// Message is not supported by actor
    #[error("Message is not supported by actor")]
    MessageNotSupported,
}

/// Actor communication error
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
#[error("Actor address error: {error} [{message}] Actor[{actor}] id:`{actor_id}` error: {error}")]
pub struct ActorAddressError {
    /// Actor name
    pub actor: ActorName,
    /// Message name
    pub message: MessageName,
    /// Actor id
    pub actor_id: String,
    /// Error
    pub error: ActorAddressInnerError,
}

impl ActorAddressError {
    /// Creates a new actor address error from a message send error
    pub fn from_send_err<'a, A: VirtualActor>(
        actor_id: &'a A::Id,
        message_name: &'a MessageName,
        error: MessageSendError,
    ) -> Self {
        Self {
            actor: A::name(),
            message: message_name.clone(),
            actor_id: format!("{actor_id:?}"),
            error: ActorAddressInnerError::SendError(error),
        }
    }

    /// Creates a new actor address error from a remote send error
    pub fn from_remote_send_err<'a, A: VirtualActor>(
        actor_id: &'a A::Id,
        message_name: &'a MessageName,
        error: String,
    ) -> Self {
        Self {
            actor: A::name(),
            message: message_name.clone(),
            actor_id: format!("{actor_id:?}"),
            error: ActorAddressInnerError::RemoteSendError(error),
        }
    }

    /// Creates a new actor address error from an activation error
    pub fn from_activation_err<'a, A: VirtualActor>(
        actor_id: &'a A::Id,
        message_name: &'a MessageName,
        error: ActorActivationError,
    ) -> Self {
        Self {
            actor: A::name(),
            message: message_name.clone(),
            actor_id: format!("{actor_id:?}"),
            error: ActorAddressInnerError::ActorActivationError(error),
        }
    }

    /// Creates [`MessageNotSupported`] error
    pub fn from_not_supported<'a, A: VirtualActor>(
        actor_id: &'a A::Id,
        message_name: &'a MessageName,
    ) -> Self {
        Self {
            actor: A::name(),
            message: message_name.clone(),
            actor_id: format!("{actor_id:?}"),
            error: ActorAddressInnerError::MessageNotSupported,
        }
    }

    /// Creates a new actor address error from a responder error
    pub fn from_responder_error<'a, A: VirtualActor, M: Message>(
        id: &'a A::Id,
        err: ResponderError,
    ) -> Self {
        let processing_err = MessageProcessingError::from(err);
        let send_err = MessageSendError::from(processing_err);
        Self::from_send_err::<A>(id, &M::name(), send_err)
    }

    /// Creates a new actor address error from a promise error
    pub fn from_promise_error<'a, A: VirtualActor, M: Message>(id: &'a A::Id, err: PromiseError) -> Self {
        let responder_err = ResponderError::from(err);
        Self::from_responder_error::<A, M>(id, responder_err)
    }

    /// Creates a new actor address error from a message processing error
    pub fn from_message_processing_error<'a, A: VirtualActor, M: Message>(
        id: &'a A::Id,
        err: MessageProcessingError,
    ) -> Self {
        let send_error = MessageSendError::from(err);
        Self::from_send_err::<A>(id, &M::name(), send_error)
    }

    /// Converts a message send error for a dropped actor handle
    pub fn handle_dropped<'a, A: VirtualActor>(actor_id: &'a A::Id, message_name: &'a MessageName) -> Self {
        Self {
            actor: A::name(),
            message: message_name.clone(),
            actor_id: format!("{actor_id:?}"),
            error: ActorAddressInnerError::ActorHandleDropped,
        }
    }

    /// Converts a message send error for a dropped actor handle
    pub fn registry_dropped<'a, A: VirtualActor>(actor_id: &'a A::Id, message_name: &'a MessageName) -> Self {
        let err = ActorActivationError::RegistryIsDropped;
        Self {
            actor: A::name(),
            message: message_name.clone(),
            actor_id: format!("{actor_id:?}"),
            error: ActorAddressInnerError::from(err),
        }
    }
}
