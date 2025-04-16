use v_async_runtime::AsyncRuntime;
use v_core::{
    context::RuntimeContext,
    executor::registry::ExecutorRegistryBuilder,
    local_address::LocalActorAddress,
    registry::{ActorActivationError, RegistryBuilder, VirtualActorRegistry},
    virtual_actor::VirtualActor,
};

/// V-Actor Runtime
pub struct VRuntime<R: AsyncRuntime> {
    ctx: RuntimeContext<R>,
    actor_registry: VirtualActorRegistry<R>,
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
}
