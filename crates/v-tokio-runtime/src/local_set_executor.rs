use std::future::Future;

use v_async_runtime::{LocalSetExecutor, LocalSpawner, LocalTaskHandle, LocalTaskHandleError};

#[derive(Default)]
pub struct TokioLocalSetExecutor {
    local_set: tokio::task::LocalSet,
}

impl LocalSetExecutor for TokioLocalSetExecutor {
    type Spawner = TokioLocalSpawner;

    #[allow(clippy::future_not_send)]
    async fn run<T, F, Fut>(self, f: F) -> T
    where
        F: FnOnce(Self::Spawner) -> Fut,
        Fut: Future<Output = T>,
    {
        let spawner = TokioLocalSpawner;
        let fut = f(spawner);
        self.local_set.run_until(fut).await
    }

    fn spawn_local<T, F>(&self, f: F) -> <Self::Spawner as LocalSpawner>::TaskHandle<T>
    where
        F: Future<Output = T> + 'static,
        T: Send + 'static,
    {
        let handle = self.local_set.spawn_local(f);
        TokioLocalTaskHandle::new(handle)
    }

    #[allow(clippy::future_not_send)]
    async fn wait_all(self) {
        self.local_set.await;
    }
}

pub struct TokioLocalTaskHandle<T: Send> {
    task_handle: tokio::task::JoinHandle<T>,
}

impl<T: Send> TokioLocalTaskHandle<T> {
    pub const fn new(task_handle: tokio::task::JoinHandle<T>) -> Self {
        Self { task_handle }
    }
}

impl<T: Send> LocalTaskHandle<T> for TokioLocalTaskHandle<T> {
    fn is_finished(&self) -> bool {
        self.task_handle.is_finished()
    }

    async fn join(self) -> Result<T, LocalTaskHandleError> {
        self.task_handle
            .await
            .map_err(|err| match err.try_into_panic() {
                Ok(panic) => LocalTaskHandleError::Panic(panic),
                Err(join_err) => LocalTaskHandleError::JoinError(format!("{join_err}")),
            })
    }
}

#[derive(Clone)]
pub struct TokioLocalSpawner;

impl LocalSpawner for TokioLocalSpawner {
    fn spawn_local<T, F>(&self, f: F) -> Self::TaskHandle<T>
    where
        F: Future<Output = T> + 'static,
        T: Send + 'static,
    {
        let task_handle = tokio::task::spawn_local(f);
        TokioLocalTaskHandle::new(task_handle)
    }

    type TaskHandle<T: Send> = TokioLocalTaskHandle<T>;
}
