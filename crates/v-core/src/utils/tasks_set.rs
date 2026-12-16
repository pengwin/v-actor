use std::time::Duration;

use futures_lite::FutureExt;
use parking_lot::Mutex;
use v_async_runtime::{AsyncRuntime, LocalSetExecutor, LocalSpawner, LocalTaskHandle};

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
        let fut = async {
            self.local_set.wait_all().await;
            true
        };
        let timeout_fut = async {
            DefaultRuntime::sleep(self.timeout).await;
            false
        };

        let res = fut.or(timeout_fut).await;
        if !res {
            let tally = v_verified_core::shutdown::WaitTally::all_timed_out(total);
            return TasksLocalSetWaitResult {
                finished: tally.finished,
                timed_out: tally.timed_out,
                total: tally.total,
            };
        }

        let items = Self::collect_items(&self.handlers);
        let mut tally = v_verified_core::shutdown::WaitTally::new(items.len());

        for h in items {
            let fut = async {
                // if not finished return timeout
                if !h.is_finished() {
                    return false;
                }
                h.join().await.unwrap_or(false)
            };
            let timeout_fut = async {
                DefaultRuntime::sleep(self.timeout).await;
                false
            };
            let res = fut.or(timeout_fut).await;
            tally.record(res);
        }

        TasksLocalSetWaitResult {
            finished: tally.finished,
            timed_out: tally.timed_out,
            total: tally.total,
        }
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

    fn collect_items(handlers: &Mutex<Vec<TaskJoinHandle<bool>>>) -> Vec<TaskJoinHandle<bool>> {
        let mut lock = handlers.lock();
        lock.drain(..).collect::<Vec<_>>()
    }
}
