use crate::utils::CancellationToken;

/// Trait for context
pub trait Context {
    /// Check if the context is still valid and handle is not dropped
    fn is_valid(&self) -> bool;

    /// Returns a reference to the cancellation token
    fn cancellation_token(&self) -> &CancellationToken;
}
