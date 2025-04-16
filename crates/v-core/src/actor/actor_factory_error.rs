use std::error::Error;

/// Error type for [`ActorFactory`]
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
#[error("ActorFactoryError: {message} caused by {error_source:?}")]
pub struct ActorFactoryError {
    /// Error message
    pub message: String,
    /// Error source
    pub error_source: Option<String>,
}

impl ActorFactoryError {
    /// Creates a new `ActorFactoryError` from panic arguments
    #[must_use]
    pub fn from_error<E: Error + 'static>(err: &E) -> Self {
        Self {
            message: err.to_string(),
            error_source: err.source().map(std::string::ToString::to_string),
        }
    }
}
