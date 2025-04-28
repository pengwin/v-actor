mod from_message_trait;
mod handle_by_trait;

use std::collections::HashSet;

use v_async_runtime::AsyncRuntime;

use super::{Message, MessageName, Responder};

pub use from_message_trait::FromMessage;
pub use handle_by_trait::HandleBy;

/// Envelope for messages for an actor.
pub trait Envelope<R: AsyncRuntime>: Send {
    /// The name of the message
    fn message_name(&self) -> MessageName;

    /// The set of supported messages which can be wrapped in this envelope.
    fn supported_messages() -> HashSet<MessageName>;
}

/// Default envelope implementation as placeholder for envelope.
pub type DefaultEnvelope<R> = ((), Option<Responder<R, ()>>);

impl<R: AsyncRuntime> Envelope<R> for DefaultEnvelope<R> {
    fn message_name(&self) -> MessageName {
        <() as Message>::name()
    }

    fn supported_messages() -> HashSet<MessageName> {
        let mut res = HashSet::new();
        res.insert(<() as Message>::name());
        res
    }
}
