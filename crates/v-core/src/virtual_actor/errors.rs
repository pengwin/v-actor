use crate::{mailbox::MailboxSenderError, utils::PromiseError};

/// Message send error
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum MessageSendError {
    /// Mailbox send error
    #[error("Mailbox send error: {0}")]
    MailboxSendError(#[from] MailboxSenderError),
    /// Message receiver error
    #[error("Response receive error: {0}")]
    ResponsePromiseError(#[from] PromiseError),
}
