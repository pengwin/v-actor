use crate::{mailbox::MailboxSenderError, message::MessageProcessingError, utils::PromiseError};

/// Message send error
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum MessageSendError {
    /// Empty handle
    #[error("Empty handle")]
    EmptyHandle,
    /// Mailbox send error
    #[error("Mailbox send error: {0}")]
    MailboxSendError(#[from] MailboxSenderError),
    /// Message receiver error
    #[error("Response receive error: {0}")]
    ResponsePromiseError(#[from] PromiseError),
    /// Message receiver error
    #[error("Actor was not able to process message: {0}")]
    MessageProcessingError(#[from] MessageProcessingError),
}
