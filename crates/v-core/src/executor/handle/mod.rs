mod errors;
mod weak;

use std::time::Duration;

use v_async_runtime::AsyncRuntime;

use crate::actor_runner::{SpawnActorMessage, VirtualActorSpawner};
use crate::{actor_runner::VirtualActorBundleFactory, virtual_actor::VirtualActor};

use crate::virtual_actor::{ActorHandle, ActorTaskJoinHandle};

type SpawnerHandle<R> = ActorHandle<R, VirtualActorSpawner>;

/// Export
pub use errors::ActorSpawnError;
pub use weak::WeakExecutorHandle;

/// Handler for [`Executor`]
pub struct ExecutorHandle<R: AsyncRuntime> {
    spawner_handle: SpawnerHandle<R>,
}

impl<R> ExecutorHandle<R>
where
    R: AsyncRuntime,
{
    /// Creates a new [`ExecutorHandler`]
    pub(crate) const fn new(spawner_handle: SpawnerHandle<R>) -> Self {
        Self { spawner_handle }
    }

    /// Spawns a new actor with the given id and bundle factory.
    pub async fn spawn<A, P>(
        &self,
        id: A::Id,
        bundle_factory: &P,
    ) -> Result<ActorHandle<R, A>, ActorSpawnError>
    where
        A: VirtualActor,
        P: VirtualActorBundleFactory<R, A>,
    {
        let bundle = bundle_factory.create(id);
        let runner = bundle.runner;
        let mailbox_promise = bundle.mailbox_promise;

        let spawn_message = SpawnActorMessage::<R>::new(runner);
        let task_handle = self.spawner_handle.send(spawn_message).await?;
        let mut actor_task = ActorTaskJoinHandle::new(task_handle);

        if let Some(res) = actor_task.wait(Duration::from_millis(500)).await {
            if let Err(err) = res {
                return Err(ActorSpawnError::ActorFinishedWithError(err));
            }
            return Err(ActorSpawnError::ActorFinishedWithoutError);
        }

        let mailbox = mailbox_promise.wait().await?;

        Ok(ActorHandle::new(mailbox, actor_task))
    }

    /// Returns a [`WeakExecutorHandler`] for this [`ExecutorHandler`].
    #[must_use]
    pub fn downgrade(&self) -> WeakExecutorHandle<R> {
        WeakExecutorHandle::new(self.spawner_handle.downgrade())
    }
}
