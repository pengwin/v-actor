//! Pure round-robin index scheduling core extracted from `v-core`
//! for formal verification in Lean 4 via Aeneas.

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

/// Errors returned by [`RoundRobin::new`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundRobinError {
    /// Cannot construct a round-robin scheduler with zero slots.
    EmptySlots,
}

/// Stateful pure round-robin scheduler core.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoundRobin {
    /// Total number of slots.
    pub len: usize,
    /// Next slot index to be yielded.
    pub next_index: usize,
}

impl RoundRobin {
    /// Creates a new [`RoundRobin`] scheduler for `len` slots.
    ///
    /// # Errors
    ///
    /// Returns [`RoundRobinError::EmptySlots`] when `len == 0`.
    pub const fn new(len: usize) -> Result<Self, RoundRobinError> {
        if len == 0 {
            Err(RoundRobinError::EmptySlots)
        } else {
            Ok(Self { len, next_index: 0 })
        }
    }

    /// Yields the current slot index and advances the internal cursor.
    ///
    /// Returns `None` if `self.len == 0` or the cursor is out of bounds.
    pub const fn next_slot(&mut self) -> Option<usize> {
        if self.len == 0 || self.next_index >= self.len {
            return None;
        }
        let current = self.next_index;
        self.next_index = if current + 1 == self.len {
            0
        } else {
            current + 1
        };
        Some(current)
    }

    /// Picks an item from `items` using the next round-robin slot.
    ///
    /// Formally verified in Lean 4 to never panic on slice indexing.
    pub const fn pick_from_slice(&mut self, items: &[u32]) -> Option<u32> {
        if items.len() != self.len {
            return None;
        }
        match self.next_slot() {
            Some(idx) => Some(items[idx]),
            None => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::{RoundRobin, RoundRobinError, step_index};

    #[rstest]
    #[case(0, 0, None)]
    #[case(0, 3, Some(1))]
    #[case(1, 3, Some(2))]
    #[case(2, 3, Some(0))]
    #[case(3, 3, Some(0))]
    #[case(usize::MAX, 3, Some(0))]
    fn test_step_index(
        #[case] current: usize,
        #[case] len: usize,
        #[case] expected: Option<usize>,
    ) {
        assert_eq!(step_index(current, len), expected);
    }

    #[test]
    fn test_round_robin_empty_rejected() {
        assert_eq!(RoundRobin::new(0), Err(RoundRobinError::EmptySlots));
    }

    #[test]
    fn test_round_robin_cycle() {
        let mut rr = RoundRobin::new(3);
        let Ok(ref mut rr) = rr else {
            unreachable!("len > 0 must construct Ok");
        };
        let nodes = [10, 20, 30];
        assert_eq!(rr.pick_from_slice(&nodes), Some(10));
        assert_eq!(rr.pick_from_slice(&nodes), Some(20));
        assert_eq!(rr.pick_from_slice(&nodes), Some(30));
        assert_eq!(rr.pick_from_slice(&nodes), Some(10));
    }
}
