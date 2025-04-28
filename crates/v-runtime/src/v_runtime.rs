use std::time::Duration;

use v_async_runtime::AsyncRuntime;
use v_core::{
    context::RuntimeContext,
    executor::registry::{ExecutorRegistry, ExecutorRegistryBuilder},
    local_address::LocalActorAddress,
    registry::{ActorActivationError, RegistryBuilder, VirtualActorRegistry},
    utils::TasksLocalSet,
    virtual_actor::VirtualActor,
};

/// V-Actor Runtime
pub struct VRuntime<R: AsyncRuntime> {
    ctx: RuntimeContext<R>,
    actor_registry: VirtualActorRegistry<R>,
    executor_registry: ExecutorRegistry<R>,
}

impl<R: AsyncRuntime> VRuntime<R> {
    /// Create a new [`VRuntime`]
    #[must_use]
    pub fn new(
        executor_registry: ExecutorRegistryBuilder<R>,
        actor_registry: RegistryBuilder<R>,
    ) -> Self {
        let executor_registry = executor_registry.build();
        let actor_registry = actor_registry.build();
        let ctx = RuntimeContext::new(&actor_registry, &executor_registry);
        Self {
            ctx,
            actor_registry,
            executor_registry,
        }
    }

    /// Returns an actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub fn addr<A>(&self, id: A::Id) -> Result<LocalActorAddress<R, A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        if !self.actor_registry.contains::<A>() {
            return Err(ActorActivationError::ActorNotFound(A::name().to_string()));
        }

        self.actor_registry.addr(id, &self.ctx)
    }

    /// Shutdown the runtime
    pub async fn shutdown(&self) {
        let timeout = Duration::from_secs(1);
        self.graceful_shutdown(timeout).await;

        self.ctx.ct().cancel();
        self.wait_shutdown(timeout).await;
        self.wait_executor_shutdown(timeout).await;
    }

    /// Gracefully shuts down all actors
    async fn graceful_shutdown(&self, timeout: Duration) -> bool {
        let mut local_set = TasksLocalSet::new(timeout);
        self.actor_registry.graceful_shutdown(&mut local_set);
        let result = local_set.wait().await;
        if result.timed_out > 0 {
            eprintln!(
                "Unable to gracefully shutdown all actors. {}/{} tasks are timed out",
                result.timed_out, result.total
            );
            return false;
        }
        true
    }

    /// Wait actors for shutdown
    async fn wait_shutdown(&self, timeout: Duration) -> bool {
        let mut local_set = TasksLocalSet::new(timeout);
        self.actor_registry.wait_shutdown(&mut local_set, timeout);
        let result = local_set.wait().await;
        if result.timed_out > 0 {
            eprintln!(
                "Unable to gracefully shutdown all actors. {}/{} tasks are timed out",
                result.timed_out, result.total
            );
            return false;
        }
        true
    }

    /// Wait actors for shutdown
    async fn wait_executor_shutdown(&self, timeout: Duration) -> bool {
        let result = self.executor_registry.wait_shutdown(timeout).await;
        if result.timed_out > 0 {
            eprintln!(
                "Unable to gracefully shutdown all executors. {}/{} tasks are timed out",
                result.timed_out, result.total
            );
            return false;
        }
        true
    }
}
