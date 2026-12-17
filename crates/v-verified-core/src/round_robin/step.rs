/// Computes the next round-robin index for `fetch_update`-style atomic loops.
///
/// Returns `None` when `len == 0`. Otherwise wraps to `0` once `current >= len - 1`,
/// avoiding the off-by-one overflow bug (`v == count`) and `usize` overflow.
#[must_use]
pub const fn step_index(current: usize, len: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    if current >= len - 1 {
        Some(0)
    } else {
        Some(current + 1)
    }
}
