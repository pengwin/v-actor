use crate::utils::PromiseError;

/// Message responder
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum ResponderError {
    /// Unable to resolve promise
    #[error("Unable to resolve promise: {0}")]
    Resolve(#[from] PromiseError),
}
