use v_async_runtime::AsyncRuntime;

use crate::message::Message;

use super::{EnvelopeTuple, MessageEnvelope};

/// Factory for enveloper to create an envelope from a message and respond channel if result is expected.
pub trait FromMessage< M: Message>:
    MessageEnvelope + From<EnvelopeTuple< M>> + TryInto<EnvelopeTuple< M>, Error = Self>
{
}

impl< M: Message, T> FromMessage< M> for T where
    T: MessageEnvelope + From<EnvelopeTuple< M>> + TryInto<EnvelopeTuple< M>, Error = Self>
{
}
