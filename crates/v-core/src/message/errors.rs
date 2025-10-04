use std::any::Any;

use crate::utils::unwrap_panic_message;

use super::ResponderError;

/// Message processing error
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum MessageProcessingError {
    /// Response send error
    #[error("Response send error: '{0}'")]
    ResponseSendError(#[from] ResponderError),
    /// Handler panics
    #[error("Handler panics: '{0}'")]
    HandlerPanic(String),
    /// Other error
    #[error("InvalidMessage: '{0}'")]
    InvalidMessage(String),
}

impl From<&Box<dyn Any + Send>> for MessageProcessingError {
    fn from(panic_err: &Box<dyn Any + Send>) -> Self {
        Self::from_panic(panic_err)
    }
}

impl From<Box<dyn Any + Send>> for MessageProcessingError {
    fn from(panic_err: Box<dyn Any + Send>) -> Self {
        Self::from(&panic_err)
    }
}

impl MessageProcessingError {
    /// Creates a new `MessageProcessingError` from panic arguments
    #[must_use]
    pub fn from_panic(panic_args: &Box<dyn Any + Send>) -> Self {
        Self::HandlerPanic(unwrap_panic_message(panic_args))
    }
}
