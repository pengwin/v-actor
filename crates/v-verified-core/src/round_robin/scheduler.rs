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
