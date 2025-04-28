use v_async_runtime::MpscSenderError;

use crate::utils::PromiseError;

/// Reasons for actor stopping
#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ActorStoppedReasons {
    /// Actor context dropped
    ActorContextDropped,
    /// Graceful cancellation requested
    GracefulCancellationRequested,
    /// Actor task is finished
    ActorTaskFinished,
}

/// Mailbox sender error
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum MailboxSenderError {
    /// Underlying sender error
    #[error("Channel error: {0}")]
    SenderError(#[from] MpscSenderError),
    /// Sending cancelled
    #[error("Sending cancelled")]
    SendingCancelled,
    /// Underlying sender error
    #[error("Actor stopped. Reason: {0:?}")]
    ActorStopped(ActorStoppedReasons),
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
