/// Oneshot sender error
#[derive(Debug, Clone, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum OneshotSenderError {
    /// Underlying channel error
    #[error("Channel error: {0}")]
    ChannelError(String),
}

/// Oneshot receiver error
#[derive(Debug, Clone, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum OneshotReceiverError {
    /// Underlying channel error
    #[error("Channel error: {0}")]
    ChannelError(String),
}
