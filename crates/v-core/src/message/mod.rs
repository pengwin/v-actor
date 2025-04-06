//! This module contains traits for actor message and envelope for a message.

mod errors;
mod envelope;
mod message_name;
mod responder;

mod handler_trait;

pub use envelope::{Envelope, FromMessage, HandleBy};
pub use message_name::MessageName;

pub use handler_trait::MessageHandler;
pub use responder::{ResponderError, Responder};
pub use errors::MessageProcessingError;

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
        ""
    }
}
