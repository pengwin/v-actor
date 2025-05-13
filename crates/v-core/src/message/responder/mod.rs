mod error;

use v_async_runtime::AsyncRuntime;

use crate::utils::PromiseResolver;

use super::{Message, MessageProcessingError};

pub use error::ResponderError;

type Response<M> = Result<<M as Message>::Result, MessageProcessingError>;

/// Responder to the actor message
pub struct Responder< M: Message> {
    resolver: PromiseResolver< Response<M>>,
}

impl< M: Message> From<PromiseResolver< Response<M>>> for Responder< M> {
    fn from(resolver: PromiseResolver< Response<M>>) -> Self {
        Self::new(resolver)
    }
}

impl< M: Message> Responder< M> {
    /// Creates a new responder
    const fn new(resolver: PromiseResolver< Response<M>>) -> Self {
        Self { resolver }
    }

    /// Send response or error back to the sender
    ///
    /// # Errors
    ///
    /// Error if unable to send response
    pub fn respond(self, result: Response<M>) -> Result<(), ResponderError> {
        self.resolver.resolve(result)?;
        Ok(())
    }
}
