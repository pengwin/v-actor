use std::time::Duration;

/// How long the instances of an actor type live, set with its [`super::ActorParameters`] when
/// the type is registered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lifetime {
    /// The garbage collector of the type checks every instance each `gc_period` and stops one
    /// that handled no message for `idle_timeout`; the next message starts it again.
    Collected {
        /// How long an instance may go without messages.
        idle_timeout: Duration,
        /// How often the garbage collector checks.
        gc_period: Duration,
    },
    /// The instances live until they are stopped or the runtime shuts down; the type has no
    /// garbage collector. For actors that keep state or work in the background and get few
    /// messages: runtime services, connections, listeners.
    Pinned,
}

impl Lifetime {
    /// One minute without messages, checked every 100 ms.
    pub const DEFAULT: Self = Self::Collected {
        idle_timeout: Duration::from_secs(60),
        gc_period: Duration::from_millis(100),
    };
}

impl Default for Lifetime {
    fn default() -> Self {
        Self::DEFAULT
    }
}
