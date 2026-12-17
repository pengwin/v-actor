//! This module contains traits for actor message and envelope for a message.

mod envelope;
mod errors;
mod handler_trait;
mod message_name;
mod message_trait;
mod responder;

pub use envelope::{DefaultEnvelope, EnvelopeTuple, FromMessage, HandleBy, MessageEnvelope};
pub use errors::MessageProcessingError;
pub use handler_trait::MessageHandler;
pub use message_name::MessageName;
pub use message_name::name_literal;
pub use message_trait::*;
pub use responder::{Responder, ResponderError};
