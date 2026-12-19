use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Timing of the consensus of a node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaftSettings {
    /// How often the leader sends a heartbeat.
    pub heartbeat: Duration,
    /// A follower that hears no leader for a random time between these starts an election.
    pub election_timeout: (Duration, Duration),
    /// How long a membership change keeps looking for the leader before it fails.
    pub change_timeout: Duration,
    /// Pause before a membership change tries the next node.
    pub retry_pause: Duration,
    /// Which start of the process of the node this is.
    pub incarnation: u64,
}

impl RaftSettings {
    /// Heartbeats every 100 ms, elections after 400 to 800 ms of silence, membership changes
    /// for up to 10 s, and an incarnation from the clock.
    #[must_use]
    pub fn new() -> Self {
        Self {
            heartbeat: Duration::from_millis(100),
            election_timeout: (Duration::from_millis(400), Duration::from_millis(800)),
            change_timeout: Duration::from_secs(10),
            retry_pause: Duration::from_millis(50),
            incarnation: Self::clock_incarnation(),
        }
    }

    /// An incarnation from the clock: nanoseconds since the Unix epoch.
    #[must_use]
    pub fn clock_incarnation() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| {
                u64::try_from(since.as_nanos()).unwrap_or(u64::MAX)
            })
    }
}

impl Default for RaftSettings {
    fn default() -> Self {
        Self::new()
    }
}
