mod error;

use v_async_runtime::AsyncRuntime;

use crate::utils::PromiseResolver;

use super::{Message, MessageProcessingError};

pub use error::ResponderError;

type Response<M>= Result<<M as Message>::Result, MessageProcessingError>;

/// Responder to the actor message
pub struct Responder<R: AsyncRuntime, M: Message> {
    resolver: PromiseResolver<R, Response<M>>,
}

impl<R: AsyncRuntime, M: Message> From<PromiseResolver<R, Response<M>>> for Responder<R, M> {
    fn from(resolver: PromiseResolver<R, Response<M>>) -> Self {
        Self::new(resolver)
    }
}

impl<R: AsyncRuntime, M: Message> Responder<R, M> {
    /// Creates a new responder
    const fn new(resolver: PromiseResolver<R, Response<M>>) -> Self {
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