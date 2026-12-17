/// Multi-producer, single-consumer sender errors
#[derive(Debug, Clone, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum MpscSenderError {
    /// Underlying channel error
    #[error("Channel error: {0}")]
    ChannelError(String),
    /// The send was cancelled before the channel had room for the value
    #[error("Send cancelled")]
    Cancelled,
}

/// Multi-producer, single-consumer receiver errors
#[derive(Debug, Clone, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum MpscTryReceiverError {
    /// Channel is empty
    #[error("Channel is empty")]
    Empty,
    /// Channel is closed
    #[error("Channel is closed")]
    Closed,
    /// Underlying channel error
    #[error("Channel error: {0}")]
    ChannelError(String),
}
