use std::any::Any;

use crate::{
    actor::ActorFactoryError, message::MessageProcessingError, utils::unwrap_panic_message,
};

/// [`Actor`] execution error
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum ActorRunnerError {
    /// Actor already started
    #[error("Actor already started. [{0}]")]
    AlreadyStarted(String),
    /// Actor factory error
    #[error("Actor factory error. [{0}]")]
    ActorFactoryError(#[from] ActorFactoryError),
    /// Message processing error
    #[error("Unable to process message {0}")]
    MessageProcessingError(#[from] MessageProcessingError),
    /// The actor was stopped while its factory was still creating it
    #[error("Actor stopped before it started")]
    StoppedBeforeStart,
    /// Actor Panic
    #[error("ActorPanic: {0}")]
    ActorPanic(String),
    /// Actor task join error
    #[error("ActorTaskJoinError: {0}")]
    ActorTaskJoinError(String),
}

impl From<&Box<dyn Any + Send>> for ActorRunnerError {
    fn from(panic_err: &Box<dyn Any + Send>) -> Self {
        Self::from_panic(panic_err)
    }
}

impl From<Box<dyn Any + Send>> for ActorRunnerError {
    fn from(panic_err: Box<dyn Any + Send>) -> Self {
        Self::from(&panic_err)
    }
}

impl ActorRunnerError {
    /// Creates a new `ActorRunnerError` from panic arguments
    #[must_use]
    pub fn from_panic(panic_args: &Box<dyn Any + Send>) -> Self {
        Self::ActorPanic(unwrap_panic_message(panic_args))
    }
}
