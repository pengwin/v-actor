use std::time::Duration;

use super::ClusterError;

/// How long a lease of a node lasts, how far clocks may drift, and how often a node renews.
///
/// A node holds its lease for [`LeaseSettings::duration`] from the moment it sent a renewal
/// that the leader granted, by its own clock, but acts only until [`LeaseSettings::drift`]
/// before that; the leader takes a member out only once `duration` and `drift` passed since the
/// last renewal it granted, by its clock. So a node stops acting strictly before it may be
/// removed, as long as the clocks drift apart by less than `drift` over one lease.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeaseSettings {
    duration: Duration,
    drift: Duration,
    renew_interval: Duration,
}

impl LeaseSettings {
    /// A lease of 10 s, a drift bound of 500 ms, renewed every third of the lease.
    pub const DEFAULT: Self = Self {
        duration: Duration::from_secs(10),
        drift: Duration::from_millis(500),
        renew_interval: Duration::from_millis(3_333),
    };

    /// A lease of `duration` with the drift bound `drift`, renewed every `renew_interval`.
    ///
    /// # Errors
    ///
    /// Returns an error unless a node gets at least two chances to renew before it stops
    /// acting: `2 * renew_interval < duration - 2 * drift`, with a renew interval above zero.
    pub fn new(
        duration: Duration,
        drift: Duration,
        renew_interval: Duration,
    ) -> Result<Self, ClusterError> {
        let acting = duration.saturating_sub(drift.saturating_mul(2));
        if renew_interval.is_zero() || renew_interval.saturating_mul(2) >= acting {
            return Err(ClusterError::InvalidLease(format!(
                "a renewal every {renew_interval:?} does not fit twice into a lease of \
                 {duration:?} with a drift bound of {drift:?}"
            )));
        }
        Ok(Self {
            duration,
            drift,
            renew_interval,
        })
    }

    /// How long a granted lease lasts, from the time the node sent its renewal.
    #[must_use]
    pub const fn duration(&self) -> Duration {
        self.duration
    }

    /// The bound on how far the clocks of two nodes drift apart over one lease.
    #[must_use]
    pub const fn drift(&self) -> Duration {
        self.drift
    }

    /// How often a node renews its lease.
    #[must_use]
    pub const fn renew_interval(&self) -> Duration {
        self.renew_interval
    }

    /// How long a node acts after it sent a renewal that was granted: the lease less the drift.
    #[must_use]
    pub const fn acting(&self) -> Duration {
        self.duration.saturating_sub(self.drift)
    }

    /// How long the leader waits after the last renewal it granted before it removes the node:
    /// the lease plus the drift.
    #[must_use]
    pub const fn removal_after(&self) -> Duration {
        self.duration.saturating_add(self.drift)
    }
}

impl Default for LeaseSettings {
    fn default() -> Self {
        Self::DEFAULT
    }
}
