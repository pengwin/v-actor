use std::sync::Arc;

use v_async_runtime::AsyncRuntime;
use v_core::{
    context::{RuntimeContext, WeakActorContext},
    executor::registry::ExecutorRegistryBuilder,
    local_address::{LocalActorAddress, OnActorActivation, OnActorActivationCallback},
    registry::{ActorActivationError, RegistryBuilder, VirtualActorRegistry},
    utils::BoxedSendFuture,
    virtual_actor::VirtualActor,
};

use crate::actors::gc::{GcAddr, GcAddrProvider};

pub struct ActorActivationCallback<R: AsyncRuntime, A: VirtualActor> {
    id: A::Id,
    addr: Arc<GcAddr<R, A>>,
    actor_registry: VirtualActorRegistry<R>,
}

impl<R: AsyncRuntime, A: VirtualActor> ActorActivationCallback<R, A> {
    /// Creates a new [`ActorActivationCallback`].
    ///
    /// # Panics
    ///
    /// Panics if gc actor was not registered
    #[must_use]
    pub fn new(id: &A::Id, addr: GcAddr<R, A>, actor_registry: &VirtualActorRegistry<R>) -> Self {
        Self {
            id: id.clone(),
            addr: Arc::new(addr),
            actor_registry: actor_registry.clone(),
        }
    }

    /// Creates a new [`OnActorActivation`].
    ///
    /// # Panics
    ///
    /// Panics if gc actor was not registered
    #[must_use]
    pub fn new_boxed_option(
        id: &A::Id,
        actor_registry: &VirtualActorRegistry<R>,
        ctx: &RuntimeContext<R>,
    ) -> OnActorActivation<R> {
        let addr = ctx.gc_addr::<A>();
        let addr = match addr {
            Ok(addr) => addr,
            Err(ActorActivationError::ActorNotFound(_)) => {
                return None;
            }
            Err(err) => panic!("Failed to get GcActor address: {err:?}"),
        };
        Some(Box::new(Self::new(id, addr, actor_registry)))
    }
}

impl<R: AsyncRuntime, A: VirtualActor> OnActorActivationCallback<R>
    for ActorActivationCallback<R, A>
{
    fn call<'async_trait>(
        &'async_trait self,
        weak_ctx: &'async_trait WeakActorContext<R>,
    ) -> BoxedSendFuture<'async_trait, ()>
    where
        Self: 'async_trait,
    {
        Box::pin(async move {
            if let Err(err) = self
                .addr
                .add_actor(&self.id, weak_ctx, &self.actor_registry)
                .await
            {
                eprintln!("Failed to notify GC: {err:?}");
            }
        })
    }
}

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

        let on_activation =
            ActorActivationCallback::<R, A>::new_boxed_option(&id, &self.actor_registry, &self.ctx);

        self.actor_registry.addr(id, &self.ctx, on_activation)
    }
}
