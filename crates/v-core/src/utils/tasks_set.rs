use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use futures_lite::FutureExt;
use v_async_runtime::{AsyncRuntime, LocalSetExecutor};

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

/// A local set of tasks that can be executed in a single thread.
pub struct TasksLocalSet<R: AsyncRuntime> {
    local_set: R::LocalSetExecutor,
    timeout: Duration,
    counter: Arc<AtomicUsize>,
    total: AtomicUsize,
}

impl<R: AsyncRuntime> TasksLocalSet<R> {
    /// Creates a new local set of tasks.
    #[must_use]
    pub fn new(timeout: Duration) -> Self {
        Self {
            local_set: R::LocalSetExecutor::default(),
            timeout,
            counter: Arc::new(AtomicUsize::new(0)),
            total: AtomicUsize::new(0),
        }
    }

    /// Adds a task to the local set.
    pub fn add_fut<F>(&mut self, f: F)
    where
        F: Future<Output = bool> + 'static,
    {
        let timeout = self.timeout;
        let counter = self.counter.clone();

        let wrapped_task = Self::wrap_task(timeout, counter, f);
        self.local_set.spawn_local(wrapped_task);
        self.total.fetch_add(1, Ordering::SeqCst);
    }

    /// Adds a task to the local set with a timeout.
    #[allow(clippy::future_not_send)]
    pub async fn wait(self) -> TasksLocalSetWaitResult {
        self.local_set.wait_all().await;
        let finished = self.counter.load(Ordering::SeqCst);
        let total = self.total.load(Ordering::SeqCst);
        let timed_out = total - finished;
        let total = finished + timed_out;
        TasksLocalSetWaitResult {
            finished,
            timed_out,
            total,
        }
    }

    #[allow(clippy::future_not_send)]
    async fn wrap_task<F>(timeout: Duration, counter: Arc<AtomicUsize>, task: F) -> bool
    where
        F: Future<Output = bool>,
    {
        let result = task
            .or(async {
                R::sleep(timeout).await;
                false
            })
            .await;

        if result {
            counter.fetch_add(1, Ordering::SeqCst);
        }

        result
    }
}
