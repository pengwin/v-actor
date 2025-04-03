use v_async_runtime::AsyncRuntime;

use crate::{message::Message, utils::PromiseResolver};

use super::Envelope;

/// Factory for enveloper to create an envelope from a message and respond channel if result is expected.
pub trait FromMessage<R: AsyncRuntime, M: Message>: Envelope<R> {
    /// Creates an envelope from a message and responds channel.
    ///
    /// This method is used to create an envelope from a message and a sender channel.
    /// The sender channel is used to send the result of the message back to the sender.
    ///
    /// # Arguments
    ///
    /// * `message` - The message to be wrapped in the envelope.
    /// * `promise_resolver` - The promise resolver to return the result of the message back to the sender or `None` if sender will not wait for the result.
    ///
    /// # Returns
    ///
    /// * A new envelope.
    fn from_message(
        message: M,
        promise_resolver: Option<PromiseResolver<R, <M as Message>::Result>>,
    ) -> Self;
}
