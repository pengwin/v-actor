use std::{collections::HashMap, marker::PhantomData};

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{Actor, ActorEnvelope, ActorRunnerParameters, ActorVirtualRef},
    actor_runner::ActorBundlerFactory,
    executor::ExecutorName,
    message::HandleBy,
    virtual_actor::{ActorName, VirtualActor},
};

use super::{
    OnActorActivation, VirtualActorRegistry, actor_activator::ActorActivator,
    any_activator::AnyActivator,
};

/// A builder for [`VirtualActorRegistry`].
pub struct RegistryBuilder<R: AsyncRuntime> {
    _r: PhantomData<fn(R) -> R>,
    actors: HashMap<ActorName, AnyActivator<R>>,
}

impl<R: AsyncRuntime> Default for RegistryBuilder<R> {
    fn default() -> Self {
        Self {
            _r: PhantomData,
            actors: HashMap::new(),
        }
    }
}

impl<R: AsyncRuntime> RegistryBuilder<R> {
    /// Registers an actor with a custom factory.
    ///
    /// # Panics
    ///
    /// Panics if the actor is already registered.
    #[must_use]
    pub fn register_with_parameters<LA>(
        mut self,
        executor_name: ExecutorName,
        params: ActorRunnerParameters<R, LA>,
        on_activation: OnActorActivation<R, LA::VirtualActor>,
    ) -> Self
    where
        LA: Actor<R>,
        ActorEnvelope<R, LA>: HandleBy<R, LA>,
    {
        let actor_name = ActorVirtualRef::<R, LA>::name();
        assert!(
            !self.actors.contains_key(&actor_name),
            "Actor {actor_name} already registered"
        );

        let bundler = ActorBundlerFactory::<R, LA>::new(params);
        let activator =
            ActorActivator::<R, ActorVirtualRef<R, LA>>::new(executor_name, bundler, on_activation);
        self.actors.insert(actor_name, AnyActivator::new(activator));
        self
    }

    /// Finalizes the builder and returns a [`VirtualActorRegistry`].
    #[must_use]
    pub fn build(self) -> VirtualActorRegistry<R> {
        VirtualActorRegistry::new(self.actors)
    }
}
