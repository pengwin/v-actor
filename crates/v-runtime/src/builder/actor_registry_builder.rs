use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{
        Actor, ActorEnvelope, ActorFactory, ActorId, ActorParameters, ActorRunnerParameters,
        DefaultActorFactory,
    },
    executor::ExecutorName,
    message::HandleBy,
    registry::RegistryBuilder,
};

use crate::actors::gc::{GcActor, GcActorFactory};

pub struct ActorRegistryBuilder<R: AsyncRuntime> {
    executor_name: ExecutorName,
    runtime_executor_name: ExecutorName,
    registry: RegistryBuilder<R>,
}

impl<R: AsyncRuntime> From<ActorRegistryBuilder<R>> for RegistryBuilder<R> {
    fn from(val: ActorRegistryBuilder<R>) -> Self {
        val.registry
    }
}

impl<R: AsyncRuntime> ActorRegistryBuilder<R> {
    /// Create a new [`ActorRegistryBuilder`]
    pub fn new(executor_name: ExecutorName, runtime_executor_name: ExecutorName) -> Self {
        Self {
            executor_name,
            runtime_executor_name,
            registry: RegistryBuilder::new(),
        }
    }

    /// Registers an actor which has [`DefaultActorFactory`] as its factory.
    #[must_use]
    pub fn register<LA>(self) -> Self
    where
        LA: Actor<R, Factory = DefaultActorFactory<R, LA>> + Default,
        ActorId<R, LA>: Default,
        ActorEnvelope<R, LA>: HandleBy<R, LA>,
    {
        self.register_with_parameters::<LA>(ActorRunnerParameters::default())
    }

    /// Registers an actor with a custom factory.
    ///
    /// # Panics
    ///
    /// Panics if the actor is already registered.
    #[must_use]
    pub fn register_with_factory<F>(self, factory: F) -> Self
    where
        F: ActorFactory<R>,
        ActorEnvelope<R, <F as ActorFactory<R>>::Actor>: HandleBy<R, <F as ActorFactory<R>>::Actor>,
    {
        let params = ActorRunnerParameters {
            factory,
            parameters: ActorParameters::default(),
        };
        self.register_with_parameters::<<F as ActorFactory<R>>::Actor>(params)
    }

    /// Registers an actor with a custom parameters.
    ///
    /// # Panics
    ///
    /// Panics if the actor is already registered.
    #[must_use]
    pub fn register_with_parameters<LA>(mut self, params: ActorRunnerParameters<R, LA>) -> Self
    where
        LA: Actor<R>,
        ActorEnvelope<R, LA>: HandleBy<R, LA>,
    {
        let gc_period = params.parameters.gc_period;
        self.registry = self
            .registry
            .register_with_parameters::<LA>(self.executor_name, params);

        let Some(gc_period) = gc_period else {
            // if gc_period is not set not schedule gc actor
            return self;
        };

        // register  gc actor
        let params = ActorRunnerParameters {
            factory: GcActorFactory::new(gc_period),
            parameters: ActorParameters {
                idle_timeout: None,
                ..Default::default()
            },
        };

        self.registry = self
            .registry
            .register_with_parameters::<GcActor<R, LA::VirtualActor>>(
                self.runtime_executor_name,
                params,
            );

        self
    }
}
