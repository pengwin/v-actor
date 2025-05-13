use std::{collections::HashMap,};

use crate::{
    actor::{
        ActorEnvelope, ActorFactory, ActorRunnerParameters, ActorVirtualRef, FactoryVirtualActor,
    },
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
#[derive(Default)]
pub struct RegistryBuilder {
    actors: HashMap<ActorName, AnyActivator>,
}

impl RegistryBuilder {
    /// Registers an actor with a custom factory.
    ///
    /// # Panics
    ///
    /// Panics if the actor is already registered.
    #[must_use]
    pub fn register_with_parameters<F, N>(
        mut self,
        executor_name: N,
        params: ActorRunnerParameters< F>,
        on_activation: OnActorActivation< FactoryVirtualActor< F>>,
    ) -> Self
    where
        F: ActorFactory,
        N: Into<ExecutorName>,
        ActorEnvelope< F::Actor>: HandleBy< F::Actor>,
    {
        let actor_name = ActorVirtualRef::< F::Actor>::name();
        assert!(
            !self.actors.contains_key(&actor_name),
            "Actor {actor_name} already registered"
        );

        let bundler = ActorBundlerFactory::< F>::new(params);
        let activator = ActorActivator::< ActorVirtualRef< F::Actor>>::new(
            executor_name.into(),
            bundler,
            on_activation,
        );
        self.actors.insert(actor_name, AnyActivator::new(activator));
        self
    }

    /// Finalizes the builder and returns a [`VirtualActorRegistry`].
    #[must_use]
    pub fn build(self) -> VirtualActorRegistry {
        VirtualActorRegistry::new(self.actors)
    }
}
