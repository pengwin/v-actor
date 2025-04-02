/// Multi-producer, single-consumer sender errors
#[derive(Debug, Clone, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum MpscSenderError {
    /// Underlying channel error
    #[error("Channel error: {0}")]
    ChannelError(String),
}
