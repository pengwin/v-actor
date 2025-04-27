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

use crate::{actors::gc::ActorRegistryBuilderExt, on_activation::RegisterGcCallback};

pub struct ActorRegistryBuilder<R: AsyncRuntime> {
    runtime_executor_name: ExecutorName,
    executor_name: ExecutorName,
    registry: RegistryBuilder<R>,
}

impl<R: AsyncRuntime> ActorRegistryBuilder<R> {
    /// Create a new [`ActorRegistryBuilder`]
    pub const fn new(
        executor_name: ExecutorName,
        runtime_executor_name: ExecutorName,
        registry: RegistryBuilder<R>,
    ) -> Self {
        Self {
            runtime_executor_name,
            executor_name,
            registry,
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
        let on_activation = RegisterGcCallback::<R, LA::VirtualActor>::default();
        self.registry = self
            .registry
            .register_gc(self.runtime_executor_name, &params)
            .register_with_parameters::<LA>(self.executor_name, params, on_activation.into());

        self
    }
}

#[allow(clippy::from_over_into)]
impl<R: AsyncRuntime> Into<RegistryBuilder<R>> for ActorRegistryBuilder<R> {
    fn into(self) -> RegistryBuilder<R> {
        self.registry
    }
}
