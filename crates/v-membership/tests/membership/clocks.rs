//! Clocks that run at different rates, for the timing of leases.

use std::time::{Duration, Instant};

/// Parts per million of the rate of a clock: within half the drift over one lease of 10 s
/// with a drift bound of 500 ms.
pub const MAX_RATE_PPM: i64 = 25_000;

/// A monotonic clock that reads `base` at real time zero and runs `rate_ppm` parts per million
/// fast (or slow, below zero).
pub struct Clock {
    pub base: Instant,
    pub rate_ppm: i64,
}

impl Clock {
    /// The reading of the clock `real_us` real microseconds after time zero.
    pub fn at(&self, real_us: u64) -> Instant {
        let scaled = i128::from(real_us) * i128::from(1_000_000 + self.rate_ppm) / 1_000_000;
        self.base + Duration::from_micros(u64::try_from(scaled).unwrap_or(u64::MAX))
    }

    /// The real microseconds after time zero at which the clock reads `reading`.
    pub fn real(&self, reading: Instant) -> i128 {
        let local_us =
            i128::try_from(reading.duration_since(self.base).as_micros()).unwrap_or(i128::MAX);
        local_us * 1_000_000 / i128::from(1_000_000 + self.rate_ppm)
    }
}
