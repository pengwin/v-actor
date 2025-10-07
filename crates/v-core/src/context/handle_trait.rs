use crate::context::context_trait::Context;

/// Trait for handle
pub trait Handle {
    /// Associated context type
    type Context: Context;

    /// Create a new context from the handle
    fn create_context(&self) -> Self::Context;
}
