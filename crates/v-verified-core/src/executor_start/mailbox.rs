/// Normalizes a requested bounded mailbox capacity to a valid non-zero size (`>= 1`).
///
/// Prevents panics in bounded MPSC channel implementations (e.g., `tokio::sync::mpsc::channel(0)`).
#[must_use]
pub const fn mailbox_capacity(requested: usize) -> usize {
    if requested == 0 { 1 } else { requested }
}
