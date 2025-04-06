use std::{collections::HashMap, marker::PhantomData};

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{Actor, ActorEnvelope, ActorId, ActorParameters, ActorVirtualRef, DefaultActorFactory},
    actor_runner::ActorBundlerFactory,
    context::RuntimeContext,
    executor::ExecutorHandle,
    message::HandleBy,
    virtual_actor::{ActorName, VirtualActor},
};

use super::{VirtualActorRegistry, actor_activator::ActorActivator, any_activator::AnyActivator};

/// A builder for [`VirtualActorRegistry`].
pub struct RegistryBuilder<R: AsyncRuntime> {
    _r: PhantomData<fn(R) -> R>,
    runtime_context: RuntimeContext<R>,
    actors: HashMap<ActorName, AnyActivator>,
}

impl<R: AsyncRuntime> RegistryBuilder<R> {
    /// Creates a new [`RegistryBuilder`].
    #[must_use]
    pub fn new(ctx: &RuntimeContext<R>) -> Self {
        Self {
            _r: PhantomData,
            runtime_context: ctx.clone(),
            actors: HashMap::new(),
        }
    }

    /// Registers an actor which has [`DefaultActorFactory`] as its factory.
    #[must_use]
    pub fn register<LA>(self, executor: &ExecutorHandle<R>) -> Self
    where
        LA: Actor<R, Factory = DefaultActorFactory<R, LA>> + Default,
        ActorId<R, LA>: Default,
        ActorEnvelope<R, LA>: HandleBy<R, LA>,
    {
        self.register_with_parameters::<LA>(executor, ActorParameters::default())
    }

    /// Registers an actor with a custom factory.
    ///
    /// # Panics
    ///
    /// Panics if the actor is already registered.
    #[must_use]
    pub fn register_with_parameters<LA>(
        mut self,
        executor: &ExecutorHandle<R>,
        params: ActorParameters<R, LA>,
    ) -> Self
    where
        LA: Actor<R>,
        ActorEnvelope<R, LA>: HandleBy<R, LA>,
    {
        let actor_name = ActorVirtualRef::<R, LA>::name();
        let packager = ActorBundlerFactory::<R, LA>::new(params);
        let activator = ActorActivator::<R, ActorVirtualRef<R, LA>>::new(
            executor,
            &self.runtime_context,
            packager,
        );
        assert!(
            !self.actors.contains_key(&actor_name),
            "Actor {actor_name} already registered"
        );
        self.actors.insert(actor_name, AnyActivator::new(activator));
        self
    }

    /// Finalizes the builder and returns a [`VirtualActorRegistry`].
    #[must_use]
    pub fn build(self) -> VirtualActorRegistry<R> {
        VirtualActorRegistry::new(self.actors)
    }
}
