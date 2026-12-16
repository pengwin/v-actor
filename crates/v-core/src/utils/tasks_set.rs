use std::time::Duration;

use futures_lite::FutureExt;
use parking_lot::Mutex;
use v_async_runtime::{AsyncRuntime, LocalSetExecutor, LocalSpawner, LocalTaskHandle};
use v_verified_core::shutdown::WaitTally;

use crate::DefaultRuntime;

/// Result of waiting for tasks in the local set.
#[derive(Debug)]
pub struct TasksLocalSetWaitResult {
    /// Number of tasks that finished successfully.
    pub finished: usize,
    /// Number of tasks that timed out.
    pub timed_out: usize,
    /// Total number of tasks that were added to the local set.
    pub total: usize,
}

impl From<WaitTally> for TasksLocalSetWaitResult {
    fn from(tally: WaitTally) -> Self {
        Self {
            finished: tally.finished,
            timed_out: tally.timed_out,
            total: tally.total,
        }
    }
}

type TaskJoinHandle<T> = <<<DefaultRuntime as AsyncRuntime>::LocalSetExecutor as LocalSetExecutor>::Spawner as LocalSpawner>::TaskHandle<T>;

/// A local set of tasks that can be executed in a single thread.
pub struct TasksLocalSet {
    local_set: <DefaultRuntime as AsyncRuntime>::LocalSetExecutor,
    handlers: Mutex<Vec<TaskJoinHandle<bool>>>,
    timeout: Duration,
}

impl TasksLocalSet {
    /// Creates a new local set of tasks.
    #[must_use]
    pub fn new(timeout: Duration) -> Self {
        Self {
            local_set: <DefaultRuntime as AsyncRuntime>::LocalSetExecutor::default(),
            handlers: Mutex::new(Vec::new()),
            timeout,
        }
    }

    /// Adds a task to the local set.
    pub fn add_fut<F>(&mut self, f: F)
    where
        F: Future<Output = bool> + 'static,
    {
        let timeout = self.timeout;

        let wrapped_task = Self::wrap_task(timeout, f);
        let handler = self.local_set.spawn_local(wrapped_task);
        let mut lock = self.handlers.lock();
        lock.push(handler);
    }

    /// Adds a task to the local set with a timeout.
    #[must_use]
    pub async fn wait(self) -> TasksLocalSetWaitResult {
        let total = self.handlers.lock().len();
        let wait_all = async {
            self.local_set.wait_all().await;
            true
        };

        if !Self::wrap_task(self.timeout, wait_all).await {
            return WaitTally::all_timed_out(total).into();
        }

        let items = std::mem::take(&mut *self.handlers.lock());
        let mut tally = WaitTally::new(items.len());

        for h in items {
            let join_task = async {
                // if not finished return timeout
                if !h.is_finished() {
                    return false;
                }
                h.join().await.unwrap_or(false)
            };
            tally.record(Self::wrap_task(self.timeout, join_task).await);
        }

        tally.into()
    }

    async fn wrap_task<F>(timeout: Duration, task: F) -> bool
    where
        F: Future<Output = bool>,
    {
        let timeout = async {
            DefaultRuntime::sleep(timeout).await;
            false
        };
        task.or(timeout).await
    }
}
