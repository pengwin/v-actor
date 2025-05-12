use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{
        Actor, ActorEnvelope, ActorFactory, ActorFactoryError, ActorId, ActorRunnerParameters,
        FactoryActor, FactoryVirtualActor,
    },
    context::Context,
    executor::ExecutorName,
    message::HandleBy,
    placement::ActorPlacementStrategy,
    registry::RegistryBuilder,
    virtual_actor::VirtualActor,
};

use crate::{actors::gc::ActorRegistryBuilderExt, on_activation::RegisterGcCallback};

use super::RUNTIME_EXECUTOR_NAME;

/// Registry builder for an actor
pub struct ActorRegistryBuilder<R: AsyncRuntime> {
    executor_name: ExecutorName,
    registry: RegistryBuilder<R>,
}

impl<R: AsyncRuntime> ActorRegistryBuilder<R> {
    /// Create a new [`ActorRegistryBuilder`]
    #[must_use]
    pub const fn new(executor_name: ExecutorName, registry: RegistryBuilder<R>) -> Self {
        Self {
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

    /// Registers an actor with a custom factory fn.
    ///
    /// # Panics
    ///
    /// Panics if the actor is already registered.
    #[allow(clippy::type_complexity)]
    #[must_use]
    pub fn register_async_factory<LA, F, FA>(self, factory: F) -> Self
    where
        LA: Actor<R>,
        <<LA as Actor<R>>::VirtualActor as VirtualActor>::Envelope<R>: HandleBy<R, LA>,
        F: Fn(ActorId<R, LA>, &Context<R>) -> FA + Send + Sync + 'static,
        FA: Future<Output = Result<LA, ActorFactoryError>> + Send + 'static,
    {
        self.register_with_parameters(factory.into())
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
            .register_gc(RUNTIME_EXECUTOR_NAME.clone(), &params)
            .register_with_parameters::<F, _>(
                self.executor_name.clone(),
                params,
                on_activation.into(),
            );

        self
    }
}

#[allow(clippy::from_over_into)]
impl<R: AsyncRuntime> Into<RegistryBuilder<R>> for ActorRegistryBuilder<R> {
    fn into(self) -> RegistryBuilder<R> {
        self.registry
    }
}
