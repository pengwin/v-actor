use std::{error::Error, time::Duration};

use tokio::{runtime::Runtime, task::JoinSet};

pub type BenchResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

/// Threads of the tokio runtime that sends messages; actors run on threads of their own.
const CALLER_THREADS: usize = 4;

/// The client side of a benchmark.
pub struct Caller {
    runtime: Runtime,
}

impl Caller {
    /// Starts the tokio runtime of the callers.
    ///
    /// # Panics
    ///
    /// Panics when the runtime cannot be started: there is nothing to measure then.
    pub fn new() -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(CALLER_THREADS)
            .enable_all()
            .build()
            .unwrap_or_else(|err| panic!("cannot start the caller runtime: {err}"));
        Self { runtime }
    }

    /// Runs `future` to completion on the calling thread. It prepares and ends a measurement;
    /// the measured messages are sent by tasks it spawns on the worker threads.
    pub fn block_on<F: Future>(&self, future: F) -> F::Output {
        self.runtime.block_on(future)
    }

    /// Unwraps the result of a benchmark step.
    ///
    /// # Panics
    ///
    /// Panics on an error: a benchmark of failing calls has no meaning.
    pub fn ok<T>(result: BenchResult<T>) -> T {
        result.unwrap_or_else(|err| panic!("benchmark failed: {err}"))
    }

    /// Runs `future` with [`Caller::block_on`] and unwraps its result with [`Caller::ok`].
    pub fn run<T>(&self, future: impl Future<Output = BenchResult<T>>) -> T {
        Self::ok(self.block_on(future))
    }
}

/// Waits for every task and returns the first error.
pub async fn join_all(mut tasks: JoinSet<BenchResult<()>>) -> BenchResult<()> {
    while let Some(result) = tasks.join_next().await {
        result??;
    }
    Ok(())
}

/// Splits `total` between `parts`, giving the remainder to the first ones.
pub fn share(total: u64, parts: u64, index: u64) -> u64 {
    total / parts + u64::from(index < total % parts)
}

/// Upper bound for stopping the actors after a measurement.
pub const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(60);
