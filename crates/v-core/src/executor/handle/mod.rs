mod errors;
mod weak;

use std::time::Duration;

use futures_lite::FutureExt;
use v_async_runtime::AsyncRuntime;

use crate::actor_runner::{SpawnActorMessage, VirtualActorSpawner};
use crate::context::RuntimeContext;
use crate::{actor_runner::VirtualActorBundleFactory, virtual_actor::VirtualActor};

use crate::actor_handle::ActorHandle;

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
    ///
    /// # Errors
    ///
    /// This function will return an error if:
    /// - The spawner mailbox cannot be resolved
    /// - The actor mailbox cannot be resolved
    /// - The spawner envelope cannot be sent
    /// - The actor task unexpectedly finished without errors
    /// - The actor task finished with errors
    /// - The mailbox promise times out
    pub async fn spawn<A, P>(
        &self,
        id: &A::Id,
        bundle_factory: &P,
        context: &RuntimeContext<R>,
    ) -> Result<ActorHandle<R, A>, ActorSpawnError>
    where
        A: VirtualActor,
        P: VirtualActorBundleFactory<R, A>,
    {
        let runtime_ct = context.ct();

        let timeout = context.config().task_start_timeout;

        let (weak_ctx, bundle) = bundle_factory.create(id, context);
        let runner = bundle.runner;
        let mailbox_promise = bundle.mailbox_promise;

        let spawn_message = SpawnActorMessage::<R>::new::<A>(runner);
        let mut actor_task = self
            .spawner_handle
            .send(spawn_message)
            .await
            .map_err(|e| ActorSpawnError::from(e.error))?;

        let mailbox_promise = async {
            let mailbox = mailbox_promise
                .wait()
                .await
                .map_err(ActorSpawnError::ReceiveActorMailbox)?;

            Ok(Some(mailbox))
        };

        let wait_task = async {
            let is_finished = actor_task.wait_for_finish_with_ctx(&weak_ctx).await;

            if !is_finished {
                return Ok(None);
            }

            if let Some(res) = actor_task.wait(timeout).await {
                if let Err(err) = res {
                    return Err(ActorSpawnError::ActorFinishedWithError(err));
                }
                return Err(ActorSpawnError::ActorFinishedWithoutError);
            }
            Ok(None)
        };

        let wait_ct = async {
            runtime_ct.wait().await;
            Err(ActorSpawnError::Cancelled)
        };

        let mailbox = wait_ct
            .or(mailbox_promise)
            .or(wait_task)
            .await?
            .ok_or(ActorSpawnError::WaitForMailboxTimeout)?;

        Ok(ActorHandle::new(
            bundle_factory.name(),
            mailbox,
            actor_task,
            weak_ctx,
        ))
    }

    /// Waits for the executor to finish.
    pub async fn wait_for_finish(&self, timeout: Duration) -> bool {
        self.spawner_handle.wait_shutdown(timeout).await
    }

    /// Returns a [`WeakExecutorHandler`] for this [`ExecutorHandler`].
    #[must_use]
    pub fn downgrade(&self) -> WeakExecutorHandle<R> {
        WeakExecutorHandle::new(self.spawner_handle.downgrade())
    }
}
