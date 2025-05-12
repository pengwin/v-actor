mod errors;
mod weak;

use std::time::Duration;

use futures_lite::FutureExt;
use v_async_runtime::AsyncRuntime;

use crate::actor_runner::{SpawnActorMessage, VirtualActorSpawner};
use crate::context::{MessageContext, RequestContext, RuntimeContext};
use crate::message::Message;
use crate::{actor_runner::VirtualActorBundleFactory, virtual_actor::VirtualActor};

use crate::actor_handle::ActorHandle;

type SpawnerHandle<R> = ActorHandle<R, VirtualActorSpawner>;

/// Export
pub use errors::ActorSpawnError;
pub use weak::WeakExecutorHandle;

use super::ExecutorName;

/// Handler for [`Executor`]
pub struct ExecutorHandle<R: AsyncRuntime> {
    spawner_handle: SpawnerHandle<R>,
}

impl<R> ExecutorHandle<R>
where
    R: AsyncRuntime,
{
    /// Creates a new [`ExecutorHandler`]
    #[must_use]
    pub const fn new(spawner_handle: SpawnerHandle<R>) -> Self {
        Self { spawner_handle }
    }

    /// Returns the name of the executor.
    #[must_use]
    pub fn name(&self) -> &ExecutorName {
        self.spawner_handle.id()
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
    #[tracing::instrument(
        name = "spawn_actor",
        skip(self, bundle_factory, request_ctx, context),
        fields(
            executor = ?self.name(),
            actor_id = ?id,
            virtual_actor = ?A::name(),
            actor = ?bundle_factory.name(),
        )
    )]
    pub async fn spawn<A, P>(
        &self,
        id: &A::Id,
        bundle_factory: &P,
        request_ctx: &RequestContext<R>,
        context: &RuntimeContext<R>,
    ) -> Result<ActorHandle<R, A>, ActorSpawnError>
    where
        A: VirtualActor,
        P: VirtualActorBundleFactory<R, A>,
    {
        let runtime_ct = context.ct();

        let timeout = context.config().task_start_timeout;

        let (weak_ctx, bundle) = bundle_factory.create(id, request_ctx, context);
        let runner = bundle.runner;
        let weak_ctx_promise = bundle.ctx_promise;

        let spawn_message = SpawnActorMessage::<R>::new::<A>(runner);
        let message_context = MessageContext {
            message: spawn_message,
            request_context: RequestContext {
                request_span: tracing::Span::current(),
                request_cancellation_token: request_ctx.request_cancellation_token.clone(),
            },
        };
        let mut actor_task = self.send(message_context).await??;

        let weak_ctx_future = async {
            let weak_ctx = weak_ctx_promise
                .wait()
                .await
                .map_err(ActorSpawnError::ReceiveActorContext)?;
            Ok(Some(weak_ctx))
        };

        let wait_task = async {
            let is_finished = actor_task.wait_for_finish_with_ctx(&weak_ctx).await;

            if !is_finished {
                return Ok(None);
            }

            if let Some(res) = actor_task.wait(timeout).await {
                if let Err(err) = res {
                    tracing::error!(
                        "Actor Task [{}] with id `{:?}` finished with error: {:?}",
                        A::name(),
                        &id,
                        &err
                    );
                    return Err(ActorSpawnError::ActorFinishedWithError(err));
                }
                tracing::error!(
                    "Actor Task [{}] with id `{:?}` finished without errors",
                    A::name(),
                    &id,
                );
                return Err(ActorSpawnError::ActorFinishedWithoutError);
            }
            Ok(None)
        };

        let wait_ct = async {
            runtime_ct.wait().await;
            Err(ActorSpawnError::Cancelled)
        };

        let weak_ctx = wait_ct
            .or(weak_ctx_future)
            .or(wait_task)
            .await?
            .ok_or(ActorSpawnError::WaitForMailboxTimeout)?;

        Ok(ActorHandle::new(
            id.clone(),
            bundle_factory.name(),
            actor_task,
            weak_ctx,
        ))
    }

    /// Sends a spawn message
    ///
    /// # Errors
    ///
    /// This function will return an error if actor can't be spawned
    pub async fn send(
        &self,
        spawn_message: MessageContext<R, SpawnActorMessage<R>>,
    ) -> Result<<SpawnActorMessage<R> as Message>::Result, ActorSpawnError> {
        let actor_task = self
            .spawner_handle
            .send_message(spawn_message)
            .await
            .map_err(|e| ActorSpawnError::from(e.error))?;

        Ok(actor_task)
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

    pub(crate) async fn shutdown_gracefully(&self, with_wait: bool) {
        self.spawner_handle.shutdown_gracefully(with_wait).await;
    }
}
