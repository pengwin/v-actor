use super::super::ExecutorName;
use super::ExecutorRef;
use crate::actor_task::{ActorTaskHandle, VirtualActorSpawner};
use std::time::Duration;

type SpawnerTaskHandle = ActorTaskHandle<VirtualActorSpawner>;

/// Handler for [`Executor`]
pub struct ExecutorHandle {
    spawner_handle: SpawnerTaskHandle,
}

impl ExecutorHandle {
    /// Creates a new [`ExecutorHandler`]
    #[must_use]
    pub const fn new(spawner_handle: SpawnerTaskHandle) -> Self {
        Self { spawner_handle }
    }

    /// Returns the name of the executor.
    #[must_use]
    pub fn name(&self) -> &ExecutorName {
        self.spawner_handle.id()
    }

    /// Waits for the executor to finish.
    pub async fn wait_for_finish(&self, timeout: Duration) -> bool {
        self.spawner_handle.wait_shutdown(timeout).await
    }

    /// Reference to executor ref
    #[must_use]
    pub fn weak(&self) -> ExecutorRef {
        ExecutorRef::new(
            self.spawner_handle.id().clone(),
            self.spawner_handle.actor_ref().clone(),
        )
    }

    /// Requests a graceful shutdown of the executor and optionally waits until it finishes.
    pub(crate) async fn shutdown_gracefully(&self, with_wait: bool) {
        self.spawner_handle.shutdown_gracefully(with_wait).await;
    }
}
