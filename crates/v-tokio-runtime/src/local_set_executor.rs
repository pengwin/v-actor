use std::future::Future;

use v_core_runtime::{LocalSetExecutor, LocalSpawner};

pub struct TokioLocalSetExecutor {
    local_set: tokio::task::LocalSet,
}

impl Default for TokioLocalSetExecutor {
    fn default() -> Self {
        Self {
            local_set: tokio::task::LocalSet::new(),
        }
    }
}

impl LocalSetExecutor for TokioLocalSetExecutor {
    type Spawner = TokioLocalSpawner;

    #[allow(clippy::future_not_send)]
    async fn run<T, S>(self, f: S) -> T
    where
        T: 'static,
        S: AsyncFnOnce(Self::Spawner) -> T + 'static,
    {
        let spawner = TokioLocalSpawner;
        let fut = f(spawner);
        self.local_set.run_until(fut).await
    }
}

#[derive(Clone)]
pub struct TokioLocalSpawner;

impl LocalSpawner for TokioLocalSpawner {
    fn spawn_local<F>(&self, f: F)
    where
        F: Future<Output = ()> + 'static,
    {
        tokio::task::spawn_local(f);
    }
}
