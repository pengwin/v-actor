use std::time::Duration;

/// Pause after the first failed attempt to reach a peer.
pub const BACKOFF_FIRST: Duration = Duration::from_millis(10);

/// Longest pause between attempts to reach a peer that does not answer.
pub const BACKOFF_MAX: Duration = Duration::from_secs(2);

/// Pause between attempts to reach a peer that refused the handshake: it needs a redeploy,
/// so trying often does not help.
pub const INCOMPATIBLE_RETRY: Duration = Duration::from_secs(5);

/// Pause before the next attempt after `failures` failed in a row (at least one).
///
/// It doubles from [`BACKOFF_FIRST`] up to [`BACKOFF_MAX`], or is [`INCOMPATIBLE_RETRY`] for a
/// peer that refused the handshake, and `seed` spreads it over 75% to 125% of that, so nodes
/// that lost the same peer do not all come back at the same moment.
#[must_use]
pub fn backoff(failures: u32, incompatible: bool, seed: u64) -> Duration {
    let base = if incompatible {
        INCOMPATIBLE_RETRY
    } else {
        let doublings = failures.saturating_sub(1).min(16);
        BACKOFF_FIRST
            .saturating_mul(1 << doublings)
            .min(BACKOFF_MAX)
    };
    // 75% + (0..50)% of the base, in steps of 1/1024.
    let spread = 768 + seed % 513;
    base.saturating_mul(u32::try_from(spread).unwrap_or(768)) / 1024
}
