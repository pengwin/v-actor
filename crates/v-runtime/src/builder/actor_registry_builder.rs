use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{Actor, ActorEnvelope, ActorFactory, ActorId, ActorParameters, DefaultActorFactory},
    executor::ExecutorName,
    message::HandleBy,
    registry::RegistryBuilder,
};

pub struct ActorRegistryBuilder<R: AsyncRuntime> {
    executor_name: ExecutorName,
    registry: RegistryBuilder<R>,
}

impl<R: AsyncRuntime> From<ActorRegistryBuilder<R>> for RegistryBuilder<R> {
    fn from(val: ActorRegistryBuilder<R>) -> Self {
        val.registry
    }
}

impl<R: AsyncRuntime> ActorRegistryBuilder<R> {
    /// Create a new [`ActorRegistryBuilder`]
    pub fn new(executor_name: ExecutorName) -> Self {
        Self {
            executor_name,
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
        self.register_with_parameters::<LA>(ActorParameters::default())
    }

    /// Registers an actor with a custom factory.
    ///
    /// # Panics
    ///
    /// Panics if the actor is already registered.
    #[must_use]
    pub fn register_with_factory<F>(mut self, factory: F) -> Self
    where
        F: ActorFactory<R>,
        ActorEnvelope<R, <F as ActorFactory<R>>::Actor>: HandleBy<R, <F as ActorFactory<R>>::Actor>,
    {
        let params = ActorParameters::new(65535, factory);
        self.registry = self
            .registry
            .register_with_parameters::<<F as ActorFactory<R>>::Actor>(self.executor_name, params);

        self
    }

    /// Registers an actor with a custom parameters.
    ///
    /// # Panics
    ///
    /// Panics if the actor is already registered.
    #[must_use]
    pub fn register_with_parameters<LA>(mut self, params: ActorParameters<R, LA>) -> Self
    where
        LA: Actor<R>,
        ActorEnvelope<R, LA>: HandleBy<R, LA>,
    {
        self.registry = self
            .registry
            .register_with_parameters::<LA>(self.executor_name, params);

        self
    }
}
