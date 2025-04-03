use super::handler::LocalTaskHandle;

/// Abstraction for spawner that can spawn tasks on the local executor.
pub trait LocalSpawner: Send + Sync + Clone {
    /// The type of the task handle
    type TaskHandle<T: Send>: LocalTaskHandle<T>;
    /// Spawns a local task on the `LocalSetExecutor`.
    ///
    /// Arguments:
    ///
    /// * `f`: The future to be spawned.
    fn spawn_local<T, F>(&self, f: F) -> Self::TaskHandle<T>
    where
        F: Future<Output = T> + 'static,
        T: Send + 'static;
}
