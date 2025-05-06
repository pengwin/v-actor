use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{
        ActorEnvelope, ActorFactory, ActorRunnerParameters, FactoryActor, FactoryVirtualActor,
    },
    executor::ExecutorName,
    message::HandleBy,
    placement::ActorPlacementStrategy,
    registry::RegistryBuilder,
};

use crate::{actors::gc::ActorRegistryBuilderExt, on_activation::RegisterGcCallback};

/// Registry builder for an actor
pub struct ActorRegistryBuilder<R: AsyncRuntime> {
    runtime_executor_name: ExecutorName,
    executor_name: ExecutorName,
    registry: RegistryBuilder<R>,
}

impl<R: AsyncRuntime> ActorRegistryBuilder<R> {
    /// Create a new [`ActorRegistryBuilder`]
    #[must_use]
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

    /// Registers an actor with a custom factory.
    ///
    /// # Panics
    ///
    /// Panics if the actor is already registered.
    #[must_use]
    pub fn register<T, F>(self, registration: T) -> Self
    where
        T: Into<ActorRunnerParameters<R, F>>,
        F: ActorFactory<R>,
        ActorEnvelope<R, FactoryActor<R, F>>: HandleBy<R, FactoryActor<R, F>>,
    {
        self.register_with_parameters(registration.into())
    }

    /// Registers an actor with a custom factory and a custom placement strategy.
    ///
    /// # Panics
    ///
    /// Panics if the actor is already registered.
    #[must_use]
    pub fn register_with_placement<T, F, P>(self, registration: T, placement: P) -> Self
    where
        T: Into<ActorRunnerParameters<R, F>>,
        F: ActorFactory<R>,
        P: ActorPlacementStrategy<R, FactoryVirtualActor<R, F>> + 'static,
        ActorEnvelope<R, FactoryActor<R, F>>: HandleBy<R, FactoryActor<R, F>>,
    {
        let params: ActorRunnerParameters<R, F> = registration.into();
        let params = params.with_placement_strategy(placement);
        self.register_with_parameters(params)
    }

    /// Registers an actor with a custom factory.
    ///
    /// # Panics
    ///
    /// Panics if the actor is already registered.
    #[must_use]
    pub fn register_without_placement<T, F>(self, registration: T) -> Self
    where
        T: Into<ActorRunnerParameters<R, F>>,
        F: ActorFactory<R>,
        ActorEnvelope<R, FactoryActor<R, F>>: HandleBy<R, FactoryActor<R, F>>,
    {
        let params: ActorRunnerParameters<R, F> = registration.into();
        let params = params.without_placement_strategy();
        self.register_with_parameters(params)
    }

    /// Registers an actor with a custom parameters.
    ///
    /// # Panics
    ///
    /// Panics if the actor is already registered.
    #[must_use]
    fn register_with_parameters<F>(mut self, params: ActorRunnerParameters<R, F>) -> Self
    where
        F: ActorFactory<R>,
        ActorEnvelope<R, F::Actor>: HandleBy<R, F::Actor>,
    {
        let on_activation = RegisterGcCallback::<R, FactoryVirtualActor<R, F>>::default();
        self.registry = self
            .registry
            .register_gc(self.runtime_executor_name, &params)
            .register_with_parameters::<F>(self.executor_name, params, on_activation.into());

        self
    }
}

#[allow(clippy::from_over_into)]
impl<R: AsyncRuntime> Into<RegistryBuilder<R>> for ActorRegistryBuilder<R> {
    fn into(self) -> RegistryBuilder<R> {
        self.registry
    }
}
