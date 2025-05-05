use v_async_runtime::AsyncRuntime;

use crate::message::Message;

use super::{Envelope, EnvelopeTuple};

/// Factory for enveloper to create an envelope from a message and respond channel if result is expected.
pub trait FromMessage<R: AsyncRuntime, M: Message>:
    Envelope<R> + From<EnvelopeTuple<R, M>> + TryInto<EnvelopeTuple<R, M>, Error = Self> + Sized
{
}

impl<R: AsyncRuntime, M: Message, T> FromMessage<R, M> for T where
    T: Envelope<R> + From<EnvelopeTuple<R, M>> + TryInto<EnvelopeTuple<R, M>, Error = Self>
{
}
