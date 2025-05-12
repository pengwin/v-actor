use v_async_runtime::AsyncRuntime;

use crate::message::Message;

use super::{EnvelopeTuple, MessageEnvelope};

/// Factory for enveloper to create an envelope from a message and respond channel if result is expected.
pub trait FromMessage<R: AsyncRuntime, M: Message>:
    MessageEnvelope<R> + From<EnvelopeTuple<R, M>> + TryInto<EnvelopeTuple<R, M>, Error = Self>
{
}

impl<R: AsyncRuntime, M: Message, T> FromMessage<R, M> for T where
    T: MessageEnvelope<R> + From<EnvelopeTuple<R, M>> + TryInto<EnvelopeTuple<R, M>, Error = Self>
{
}
