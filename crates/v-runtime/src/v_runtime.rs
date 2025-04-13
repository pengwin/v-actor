use std::sync::Arc;

use futures_lite::{FutureExt, future::Boxed};
use v_async_runtime::AsyncRuntime;
use v_core::{
    context::{RuntimeContext, WeakActorContext},
    executor::registry::ExecutorRegistryBuilder,
    local_address::{LocalActorAddress, OnActorActivation, OnActorActivationCallback},
    registry::{ActorActivationError, RegistryBuilder, VirtualActorRegistry},
    virtual_actor::VirtualActor,
};

use crate::actors::gc::{AddActorMessage, GcVirtualActor};

pub struct ActorActivationCallback<R: AsyncRuntime, A: VirtualActor> {
    id: A::Id,
    addr: Arc<LocalActorAddress<R, GcVirtualActor<A>>>,
}

impl<R: AsyncRuntime, A: VirtualActor> ActorActivationCallback<R, A> {
    /// Creates a new [`ActorActivationCallback`].
    ///
    /// # Panics
    ///
    /// Panics if gc actor was not registered
    #[must_use]
    pub fn new(id: &A::Id, addr: LocalActorAddress<R, GcVirtualActor<A>>) -> Self {
        Self {
            id: id.clone(),
            addr: Arc::new(addr),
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
        let addr = actor_registry.addr::<GcVirtualActor<A>>((), ctx, None);
        let addr = match addr {
            Ok(addr) => addr,
            Err(ActorActivationError::ActorNotFound(_)) => {
                return None;
            }
            Err(err) => panic!("Failed to get GcActor address: {err:?}"),
        };
        Some(Box::new(Self::new(id, addr)))
    }
}

impl<R: AsyncRuntime, A: VirtualActor> OnActorActivationCallback<R>
    for ActorActivationCallback<R, A>
{
    fn call(&self, weak_ctx: WeakActorContext<R>) -> Boxed<()> {
        let id = self.id.clone();
        let addr = self.addr.clone();
        async move {
            let msg = AddActorMessage { id, weak_ctx };
            if let Err(err) = addr.dispatch_local(msg).await {
                eprintln!("Failed to notify GC: {err:?}");
            }
        }
        .boxed()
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
