use std::time::Duration;

/// Runtime config
pub struct RuntimeConfig {
    /// Timeout to wait for an actor task to start
    pub task_start_timeout: Duration,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            task_start_timeout: Duration::from_secs(1),
        }
    }
}
