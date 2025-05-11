use v_async_runtime::AsyncRuntime;

use crate::message::Message;

use super::RequestContext;

/// Context for the [`Message`]
pub struct MessageContext<R: AsyncRuntime, M: Message> {
    /// The message to be processed
    pub message: M,
    /// Request context
    pub request_context: RequestContext<R>,
}
