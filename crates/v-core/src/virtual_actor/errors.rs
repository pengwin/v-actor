use serde::Serialize;

use crate::context::MessageContext;
use crate::message::{FromMessage, Message, MessageName, ResponderError};
use crate::transport::TransportErrorTrait;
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
    /// Splits an error that carries the rejected envelope into the error and the original message.
    pub(crate) fn map_with_data<A, M>(
        e: ErrWithData<A::Envelope, Self>,
    ) -> ErrWithData<MessageContext<M>, Self>
    where
        A: VirtualActor,
        M: Message,
        A::Envelope: FromMessage<M>,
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
    #[error("Unable to send message. Error: '{0}'")]
    LocalError(#[from] MessageSendError),
    /// Actor handle was dropped
    #[error("Actor handle was unexpectedly dropped")]
    ActorHandleDropped,
    /// Actor activation error
    #[error("Actor activation error: {0}")]
    ActorActivationError(#[from] ActorActivationError),
    /// Send error message
    #[error("Unable to send message to remote server. Transport Error: '{0:?}'")]
    TransportError(serde_json::Value),
    /// Send error message
    #[error("Unable to send message to remote server. Remote Error: '{0:?}'")]
    RemoteError(Box<ActorAddressError>),
    /// Message is not supported by actor
    #[error("Message is not supported by actor")]
    MessageNotSupported,
}

/// Actor communication error
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
#[error("Actor address error: Message[{message}] Actor[{actor}] id:`{actor_id}` error: '{error}'")]
pub struct ActorAddressError {
    /// Actor name
    pub actor: ActorName,
    /// Local actor name
    pub local_actor: Option<ActorName>,
    /// Message name
    pub message: MessageName,
    /// Actor id
    pub actor_id: String,
    /// Error
    pub error: ActorAddressInnerError,
}

impl ActorAddressError {
    /// Creates a new actor address error from a message send error
    pub fn from_local_err<A: VirtualActor>(
        actor_id: &A::Id,
        message_name: &MessageName,
        local_actor: Option<ActorName>,
        error: MessageSendError,
    ) -> Self {
        Self {
            actor: A::name(),
            local_actor,
            message: message_name.clone(),
            actor_id: format!("{actor_id:?}"),
            error: ActorAddressInnerError::LocalError(error),
        }
    }

    /// Creates a new actor address error from a transport error
    pub fn from_transport_err<A: VirtualActor, E: TransportErrorTrait>(
        id: &A::Id,
        message_name: &MessageName,
        transport_err: E,
    ) -> Self {
        match transport_err.try_as_remote_error() {
            Ok(remote_err) => Self::from_remote_err::<A>(id, message_name, remote_err),
            Err(e) => Self::from_serialized_transport_err::<A, _>(id, message_name, e),
        }
    }

    /// Creates a new actor address error from a  serialized transport error
    fn from_serialized_transport_err<A: VirtualActor, E: Serialize>(
        actor_id: &A::Id,
        message_name: &MessageName,
        error: E,
    ) -> Self {
        let error = serde_json::to_value(error).unwrap_or_else(|e| {
            serde_json::json!({
                "error": "Failed to serialize error",
                "details": e.to_string()
            })
        });
        Self {
            actor: A::name(),
            local_actor: None,
            message: message_name.clone(),
            actor_id: format!("{actor_id:?}"),
            error: ActorAddressInnerError::TransportError(error),
        }
    }

    /// Creates a new actor address error from a remote error
    pub fn from_remote_err<A: VirtualActor>(
        actor_id: &A::Id,
        message_name: &MessageName,
        remote_error: Self,
    ) -> Self {
        Self {
            actor: A::name(),
            local_actor: None,
            message: message_name.clone(),
            actor_id: format!("{actor_id:?}"),
            error: ActorAddressInnerError::RemoteError(Box::new(remote_error)),
        }
    }

    /// Creates a new actor address error from an activation error
    pub fn from_activation_err<A: VirtualActor>(
        actor_id: &A::Id,
        message_name: &MessageName,
        error: ActorActivationError,
    ) -> Self {
        Self {
            actor: A::name(),
            local_actor: None,
            message: message_name.clone(),
            actor_id: format!("{actor_id:?}"),
            error: ActorAddressInnerError::ActorActivationError(error),
        }
    }

    /// Creates [`MessageNotSupported`] error
    pub fn from_not_supported<A: VirtualActor>(
        actor_id: &A::Id,
        message_name: &MessageName,
    ) -> Self {
        Self {
            actor: A::name(),
            local_actor: None,
            message: message_name.clone(),
            actor_id: format!("{actor_id:?}"),
            error: ActorAddressInnerError::MessageNotSupported,
        }
    }

    /// Creates a new actor address error from a responder error
    pub fn from_responder_error<A: VirtualActor, M: Message>(
        id: &A::Id,
        err: ResponderError,
    ) -> Self {
        let processing_err = MessageProcessingError::from(err);
        let send_err = MessageSendError::from(processing_err);
        Self::from_local_err::<A>(id, &M::name(), None, send_err)
    }

    /// Creates a new actor address error from a promise error
    pub fn from_promise_error<A: VirtualActor, M: Message>(id: &A::Id, err: PromiseError) -> Self {
        let responder_err = ResponderError::from(err);
        Self::from_responder_error::<A, M>(id, responder_err)
    }

    /// Creates a new actor address error from a message processing error
    pub fn from_message_processing_error<A, M>(id: &A::Id, err: MessageProcessingError) -> Self
    where
        A: VirtualActor,
        M: Message,
    {
        let send_error = MessageSendError::from(err);
        Self::from_local_err::<A>(id, &M::name(), None, send_error)
    }

    /// Converts a message send error for a dropped actor handle
    pub fn handle_dropped<A>(
        actor_id: &A::Id,
        message_name: &MessageName,
        local_actor: Option<ActorName>,
    ) -> Self
    where
        A: VirtualActor,
    {
        Self {
            actor: A::name(),
            message: message_name.clone(),
            actor_id: format!("{actor_id:?}"),
            local_actor,
            error: ActorAddressInnerError::ActorHandleDropped,
        }
    }

    /// Converts a message send error for a dropped actor handle
    pub fn registry_dropped<A: VirtualActor>(actor_id: &A::Id, message_name: &MessageName) -> Self {
        let err = ActorActivationError::RuntimeIsDropped;
        Self {
            actor: A::name(),
            message: message_name.clone(),
            actor_id: format!("{actor_id:?}"),
            local_actor: None,
            error: ActorAddressInnerError::from(err),
        }
    }
}
