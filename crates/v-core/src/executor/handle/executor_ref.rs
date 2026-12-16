use futures_lite::FutureExt;

use crate::{
    actor_task::{ActorTaskHandle, SpawnActorMessage, SpawnContextFactory, VirtualActorSpawner},
    context::{ActorRef, MessageContext, RequestContext},
    executor::{ActorSpawnError, ExecutorName},
    message::Message,
    runtime::RuntimeRef,
    virtual_actor::VirtualActor,
};

/// Weak reference to an executor [`ActorContext<VirtualActorSpawner>`].
#[derive(Clone)]
pub struct ExecutorRef {
    name: ExecutorName,
    inner: ActorRef<VirtualActorSpawner>,
}

impl ExecutorRef {
    /// Creates a new executor reference from the given actor context.
    pub(super) const fn new(name: ExecutorName, inner: ActorRef<VirtualActorSpawner>) -> Self {
        Self { name, inner }
    }

    /// Gracefully shuts down the executor.
    pub fn graceful_shutdown(&self) {
        self.inner.graceful_shutdown();
    }

    /// Waits for the executor to finish.
    pub async fn wait_for_finish(&self) {
        self.inner.wait_for_finish().await;
    }

    /// Spawns a new actor with the given id and spawn context builder.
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
        skip(self, factory, request_ctx, context),
        fields(
            executor = ?self.name,
            actor_id = ?id,
            virtual_actor = ?A::name(),
            actor = ?factory.name(),
        )
    )]
    pub async fn spawn<A, F>(
        &self,
        id: &A::Id,
        factory: &F,
        request_ctx: &RequestContext,
        context: &RuntimeRef,
    ) -> Result<ActorTaskHandle<A>, ActorSpawnError>
    where
        A: VirtualActor,
        F: SpawnContextFactory<A>,
    {
        let runtime_ct = context.ct();

        let timeout = context.task_start_timeout();

        let (weak_ctx, spawn_ctx) = factory.create(id, request_ctx, context);
        let runner = spawn_ctx.runner;

        let spawn_message = SpawnActorMessage::new::<A>(runner);
        let message_context = MessageContext {
            message: spawn_message,
            request_context: RequestContext {
                request_span: tracing::Span::current(),
                request_cancellation_token: request_ctx.request_cancellation_token.clone(),
            },
        };
        let mut actor_task = self.send(message_context).await??;

        let wait_start = async {
            if weak_ctx.wait_for_start().await {
                return (
                    v_verified_core::executor_start::ActorSpawnEvent::ActorStarted,
                    None,
                );
            }
            futures_lite::future::pending().await // never resolves
        };

        let wait_task = async {
            let is_finished = actor_task.wait_for_finish_with_ctx(&weak_ctx).await;

            if !is_finished {
                return (
                    v_verified_core::executor_start::ActorSpawnEvent::TaskPollTimedOut,
                    None,
                );
            }

            if let Some(res) = actor_task.wait(timeout).await {
                if let Err(err) = res {
                    tracing::error!(
                        "Actor Task [{}] with id `{:?}` finished with error: {:?}",
                        A::name(),
                        &id,
                        &err
                    );
                    return (
                        v_verified_core::executor_start::ActorSpawnEvent::TaskFinishedWithError,
                        Some(err),
                    );
                }
                tracing::error!(
                    "Actor Task [{}] with id `{:?}` finished without errors",
                    A::name(),
                    &id,
                );
                return (
                    v_verified_core::executor_start::ActorSpawnEvent::TaskFinishedWithoutError,
                    None,
                );
            }
            (
                v_verified_core::executor_start::ActorSpawnEvent::TaskJoinTimedOut,
                None,
            )
        };

        let wait_ct = async {
            let _ = runtime_ct.wait().await;
            (
                v_verified_core::executor_start::ActorSpawnEvent::RuntimeCancelled,
                None,
            )
        };

        let (spawn_event, task_err) = wait_ct.or(wait_task).or(wait_start).await;

        match v_verified_core::executor_start::decide_actor_spawn(spawn_event) {
            v_verified_core::executor_start::ActorSpawnDecision::Started => {
                Ok(ActorTaskHandle::new(
                    id.clone(),
                    factory.name(),
                    actor_task,
                    weak_ctx,
                ))
            }
            v_verified_core::executor_start::ActorSpawnDecision::Cancelled => {
                Err(ActorSpawnError::Cancelled)
            }
            v_verified_core::executor_start::ActorSpawnDecision::StartWaitTimeout => {
                Err(ActorSpawnError::ActorStartTimeout)
            }
            v_verified_core::executor_start::ActorSpawnDecision::ActorFinishedWithoutError => {
                Err(ActorSpawnError::ActorFinishedWithoutError)
            }
            v_verified_core::executor_start::ActorSpawnDecision::ActorFinishedWithError => {
                Err(task_err.map_or(
                    ActorSpawnError::ActorFinishedWithoutError,
                    ActorSpawnError::ActorFinishedWithError,
                ))
            }
        }
    }

    /// Sends a spawn message
    ///
    /// # Errors
    ///
    /// This function will return an error if actor can't be spawned
    pub async fn send(
        &self,
        spawn_message: MessageContext<SpawnActorMessage>,
    ) -> Result<<SpawnActorMessage as Message>::Result, ActorSpawnError> {
        let actor_task = self
            .inner
            .send_message(spawn_message)
            .await
            .map_err(|e| ActorSpawnError::from(e.error))?;

        Ok(actor_task)
    }
}
