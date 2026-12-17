use super::{MessageName, name_literal};
use crate::context::{MessageContext, RequestContext};

/// Trait for actor message
pub trait Message: Send {
    /// Result type of the message
    type Result: Send + 'static;

    /// The name of the message
    fn name() -> MessageName;
}

impl Message for () {
    type Result = ();
    fn name() -> MessageName {
        static MESSAGE_NAME: MessageName = name_literal!("");
        MESSAGE_NAME.clone()
    }
}

impl<M: Message> From<M> for MessageContext<M> {
    fn from(msg: M) -> Self {
        Self {
            message: msg,
            request_context: RequestContext::default(),
        }
    }
}
