use v_async_runtime::MpscSenderError;

use crate::utils::PromiseError;

/// Mailbox sender error
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum MailboxSenderError {
    /// Underlying sender error
    #[error("Channel error: {0}")]
    SenderError(#[from] MpscSenderError),
    /// Underlying sender error
    #[error("Actor stopped")]
    ActorStopped,
    /// Waiting for result promise error
    #[error("Waiting for result error: {0}")]
    PromiseError(#[from] PromiseError),
}

/// Mailbox receiver error
#[derive(Debug, Clone, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum MailboxReceiverError {
    /// Underlying receiver error
    #[error("Channel error: {0}")]
    ReceiverError(#[from] MpscSenderError),
}
