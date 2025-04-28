use std::any::Any;

/// Unwraps the panic message from a Box<dyn Any + Send> type.
#[must_use]
pub fn unwrap_panic_message(panic_err: &Box<dyn Any + Send>) -> String {
    panic_err
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panic_err.downcast_ref::<&str>().map(|s| (*s).to_string()))
        .unwrap_or_else(|| "Unknown panic".to_string())
}
