use futures_lite::FutureExt;
use v_async_runtime::AsyncRuntime;
use v_verified_core::executor_start::{ActorSpawnDecision, ActorSpawnEvent, decide_actor_spawn};

use crate::{
    DefaultRuntime,
    actor_task::{
        ActorSpawnContext, ActorTaskHandle, SpawnActorMessage, SpawnContextFactory,
        VirtualActorSpawner,
    },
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
    #[must_use]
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

    /// Creates the context of a new actor and the handle that tracks it, without starting it.
    ///
    /// The handle is the actor instance from this moment on: whoever keeps actors apart by id
    /// must hold it before [`ExecutorRef::start`] is called, because the actor may start even
    /// when that call is cancelled.
    pub fn prepare<A, F>(
        id: &A::Id,
        factory: &F,
        request_ctx: &RequestContext,
        context: &RuntimeRef,
    ) -> (ActorTaskHandle<A>, ActorSpawnContext<A>)
    where
        A: VirtualActor,
        F: SpawnContextFactory<A>,
    {
        let (weak_ctx, spawn_ctx) = factory.create(id, request_ctx, context);
        let handle = ActorTaskHandle::without_task(id.clone(), factory.name(), weak_ctx);
        (handle, spawn_ctx)
    }

    /// Spawns a new actor with the given id and spawn context builder.
    ///
    /// # Errors
    ///
    /// See [`ExecutorRef::start`].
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
        let (handle, spawn_ctx) = Self::prepare(id, factory, request_ctx, context);
        self.start(&handle, spawn_ctx, request_ctx, context).await?;
        Ok(handle)
    }

    /// Runs a prepared actor on this executor and waits until it has started.
    ///
    /// # Errors
    ///
    /// This function will return an error if:
    /// - The spawner envelope cannot be sent
    /// - The actor task finished before the actor started, with or without an error
    /// - The actor did not start within the task start timeout
    /// - The runtime was cancelled
    #[tracing::instrument(
        skip(self, handle, spawn_ctx, request_ctx, context),
        fields(
            executor = ?self.name,
            actor_id = ?handle.id(),
            virtual_actor = ?A::name(),
            actor = ?handle.name(),
        )
    )]
    pub async fn start<A>(
        &self,
        handle: &ActorTaskHandle<A>,
        spawn_ctx: ActorSpawnContext<A>,
        request_ctx: &RequestContext,
        context: &RuntimeRef,
    ) -> Result<(), ActorSpawnError>
    where
        A: VirtualActor,
    {
        let runtime_ct = context.ct();
        let timeout = context.task_start_timeout();
        let weak_ctx = handle.actor_ref();
        // Taken while the context exists: its lifecycle outlives the instance, so an actor
        // that starts and ends before this caller looks still counts as started.
        let sender = weak_ctx.sender();

        let spawn_message = SpawnActorMessage::new::<A>(spawn_ctx.runner);
        let message_context = MessageContext {
            message: spawn_message,
            request_context: RequestContext {
                request_span: tracing::Span::current(),
                request_cancellation_token: request_ctx.request_cancellation_token.clone(),
            },
        };
        handle.set_task(self.send(message_context).await??);

        let wait_start = async {
            let started = match &sender {
                Some(sender) => sender.wait_started().await,
                None => false,
            };
            if started {
                return (ActorSpawnEvent::ActorStarted, None);
            }
            // The context was dropped before the actor started: the task is over, and
            // joining it gives the reason at once.
            if let Some(Err(err)) = handle.join_task().await {
                tracing::error!(
                    "Actor Task [{}] with id `{:?}` finished with error: {:?}",
                    A::name(),
                    handle.id(),
                    &err
                );
                return (ActorSpawnEvent::TaskFinishedWithError, Some(err));
            }
            tracing::error!(
                "Actor Task [{}] with id `{:?}` finished without errors",
                A::name(),
                handle.id(),
            );
            (ActorSpawnEvent::TaskFinishedWithoutError, None)
        };

        let wait_timeout = async {
            DefaultRuntime::sleep(timeout).await;
            (ActorSpawnEvent::TaskPollTimedOut, None)
        };

        let wait_ct = async {
            let _ = runtime_ct.wait().await;
            (ActorSpawnEvent::RuntimeCancelled, None)
        };

        let (spawn_event, task_err) = wait_ct.or(wait_start).or(wait_timeout).await;

        match decide_actor_spawn(spawn_event) {
            ActorSpawnDecision::Started => Ok(()),
            ActorSpawnDecision::Cancelled => Err(ActorSpawnError::Cancelled),
            ActorSpawnDecision::StartWaitTimeout => Err(ActorSpawnError::ActorStartTimeout),
            ActorSpawnDecision::ActorFinishedWithoutError => {
                Err(ActorSpawnError::ActorFinishedWithoutError)
            }
            ActorSpawnDecision::ActorFinishedWithError => Err(task_err.map_or(
                ActorSpawnError::ActorFinishedWithoutError,
                ActorSpawnError::ActorFinishedWithError,
            )),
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
