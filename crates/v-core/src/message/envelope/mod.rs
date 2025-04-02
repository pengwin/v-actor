mod from_message_trait;
mod handle_by_trait;

use std::collections::HashSet;

use v_core_runtime::Runtime;

use super::MessageName;

pub use from_message_trait::FromMessage;
pub use handle_by_trait::HandleBy;

/// Envelope for messages for an actor.
pub trait Envelope<R: Runtime>: Send {
    /// The name of the message
    fn message_name(&self) -> MessageName;

    /// The set of supported messages which can be wrapped in this envelope.
    fn supported_messages() -> HashSet<MessageName>;
}

impl<R: Runtime> Envelope<R> for () {
    fn message_name(&self) -> MessageName {
        ""
    }

    fn supported_messages() -> HashSet<MessageName> {
        HashSet::new()
    }
}
