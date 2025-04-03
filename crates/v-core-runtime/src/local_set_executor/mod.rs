mod error;
mod handler;
mod spawner;

pub use error::LocalTaskHandleError;
pub use handler::LocalTaskHandle;
pub use spawner::LocalSpawner;

/// Abstraction for a local executor that can run futures on the current thread.
pub trait LocalSetExecutor {
    /// The type of the spawner used to spawn tasks on this executor.
    type Spawner: LocalSpawner;

    /// Runs the given future on the current thread.
    ///
    /// Arguments:
    ///
    /// * `f`: The future which has access to the spawner.
    ///
    /// Returns:
    ///
    /// * The result of the provided future.
    fn run<T, S>(self, f: S) -> impl Future<Output = T> + 'static
    where
        T: Send + 'static,
        S: AsyncFnOnce(Self::Spawner) -> T + 'static;
}
