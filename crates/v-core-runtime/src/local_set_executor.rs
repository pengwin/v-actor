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

/// Abstraction for spawner that can spawn tasks on the local executor.
pub trait LocalSpawner: Send + Sync + Clone {
    /// Spawns a local task on the `LocalSetExecutor`.
    ///
    /// Arguments:
    ///
    /// * `f`: The future to be spawned.
    fn spawn_local<F>(&self, f: F)
    where
        F: Future<Output = ()> + 'static;
}
