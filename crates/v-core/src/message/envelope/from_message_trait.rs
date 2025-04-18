use v_async_runtime::AsyncRuntime;

use crate::message::{Message, Responder};

use super::{DefaultEnvelope, Envelope};

/// Factory for enveloper to create an envelope from a message and respond channel if result is expected.
pub trait FromMessage<R: AsyncRuntime, M: Message>: Envelope<R> + Sized {
    /// Creates an envelope from a message and responds channel.
    ///
    /// This method is used to create an envelope from a message and a sender channel.
    /// The sender channel is used to send the result of the message back to the sender.
    ///
    /// # Arguments
    ///
    /// * `message` - The message to be wrapped in the envelope.
    /// * `responder` - used to return the result of the message back to the sender or `None` if sender will not wait for the result.
    ///
    /// # Returns
    ///
    /// * A new envelope.
    fn from_message(message: M, responder: Option<Responder<R, M>>) -> Self;

    /// Tries to convert self to a message and responder.
    ///
    /// # Errors
    ///
    /// * `Self` - If the conversion fails.
    fn try_into_message(self) -> Result<(M, Option<Responder<R, M>>), Self>;
}

impl<R: AsyncRuntime> FromMessage<R, ()> for DefaultEnvelope<R> {
    fn from_message((): (), responder: Option<Responder<R, ()>>) -> Self {
        ((), responder)
    }

    fn try_into_message(self) -> Result<((), Option<Responder<R, ()>>), Self> {
        Ok((self.0, self.1))
    }
}
