//! This module contains traits for actor message and envelope for a message.

mod envelope;
mod errors;
mod message_name;
mod responder;

mod handler_trait;

pub use envelope::{DefaultEnvelope, EnvelopeTuple, FromMessage, HandleBy, MessageEnvelope};
pub use message_name::MessageName;

pub use errors::MessageProcessingError;
pub use handler_trait::MessageHandler;
pub use message_name::name_literal;
pub use responder::{Responder, ResponderError};
use v_async_runtime::AsyncRuntime;

use crate::context::{MessageContext, RequestContext};

/// Trait for actor message
pub trait Message: Send {
    /// Result type of the message
    type Result: Send + 'static;

    /// The name of the message
    fn name() -> MessageName;
}

impl Message for () {
    type Result = ();
    fn name() -> MessageName {
        static MESSAGE_NAME: MessageName = name_literal!("");
        MESSAGE_NAME.clone()
    }
}

impl<R: AsyncRuntime, M: Message> From<M> for MessageContext<R, M> {
    fn from(msg: M) -> Self {
        Self {
            message: msg,
            request_context: RequestContext::default(),
        }
    }
}

