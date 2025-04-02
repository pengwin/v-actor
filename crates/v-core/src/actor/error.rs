use std::any::Any;

/// Actor errors
#[derive(Debug, Clone, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum ActorError {
    /// Message processing error
    #[error("Message processing error: {0}")]
    MessageProcessingError(
        #[from]
        #[source]
        MessageProcessingError,
    ),
}

/// Message processing error
#[derive(Debug, Clone, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum MessageProcessingError {
    /// Panic while processing message
    #[error("Message processing error: {panic_message}")]
    Panic {
        /// Panic message
        panic_message: String,
    },
}

impl From<&Box<dyn Any + Send>> for MessageProcessingError {
    fn from(panic_err: &Box<dyn Any + Send>) -> Self {
        Self::Panic {
            panic_message: unwrap_panic_message(panic_err),
        }
    }
}

fn unwrap_panic_message(panic_err: &Box<dyn Any + Send>) -> String {
    panic_err
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panic_err.downcast_ref::<&str>().map(|s| (*s).to_string()))
        .unwrap_or_else(|| "Unknown panic".to_string())
}
