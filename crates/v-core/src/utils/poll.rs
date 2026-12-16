use std::time::Duration;

use v_async_runtime::AsyncRuntime;

use crate::DefaultRuntime;

/// Polls `is_finished` every `poll_interval` up to `wait_duration` using the verified
/// [`v_verified_core::poll::PollBudget`] countdown.
///
/// Always sleeps at least once before checking, because thread/task handles can briefly
/// report stale status immediately after startup.
pub async fn poll_until_finished(
    poll_interval: Duration,
    wait_duration: Duration,
    mut is_finished: impl FnMut() -> bool,
) -> bool {
    let wait_us = u64::try_from(wait_duration.as_micros()).unwrap_or(u64::MAX);
    let interval_us = u64::try_from(poll_interval.as_micros()).unwrap_or(u64::MAX);
    let mut budget = v_verified_core::poll::PollBudget::new(wait_us, interval_us);
    loop {
        // at least one wait, because is_finished() can return `true` after thread start
        DefaultRuntime::sleep(poll_interval).await;
        match budget.on_check(is_finished()) {
            v_verified_core::poll::PollDecision::Finished => return true,
            v_verified_core::poll::PollDecision::TimedOut => return false,
            v_verified_core::poll::PollDecision::Continue => {}
        }
    }
}
