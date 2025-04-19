mod error;
mod handler;
mod spawner;

pub use error::LocalTaskHandleError;
pub use handler::LocalTaskHandle;
pub use spawner::LocalSpawner;

/// Abstraction for a local executor that can run futures on the current thread.
pub trait LocalSetExecutor: Default {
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
    fn run<T, F, Fut>(self, f: F) -> impl Future<Output = T>
    where
        F: FnOnce(Self::Spawner) -> Fut,
        Fut: Future<Output = T>;

    /// Spawns a local task on the executor.
    fn spawn_local<T, F>(&self, f: F) -> <Self::Spawner as LocalSpawner>::TaskHandle<T>
    where
        F: Future<Output = T> + 'static,
        T: Send + 'static;

    /// Wait for all spawned tasks to finish.
    fn wait_all(self) -> impl Future<Output = ()>;
}
