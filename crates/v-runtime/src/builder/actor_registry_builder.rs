use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{
        ActorEnvelope, ActorFactory, ActorParameters, ActorRunnerParameters, FactoryActor,
        FactoryVirtualActor,
    },
    executor::ExecutorName,
    message::HandleBy,
    registry::RegistryBuilder,
};

use crate::{actors::gc::ActorRegistryBuilderExt, on_activation::RegisterGcCallback};

/// Represent Registration for an actor
pub trait ActorRegistration<R: AsyncRuntime> {
    /// Factory used to create the actor
    type ActorFactory: ActorFactory<R>;

    fn into_params(self) -> ActorRunnerParameters<R, Self::ActorFactory>;
}

impl<R, F> ActorRegistration<R> for F
where
    R: AsyncRuntime,
    F: ActorFactory<R>,
    ActorEnvelope<R, F::Actor>: HandleBy<R, F::Actor>,
{
    type ActorFactory = F;

    fn into_params(self) -> ActorRunnerParameters<R, F> {
        ActorRunnerParameters::new(ActorParameters::default(), self)
    }
}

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

    /// Registers with [`ActorFactory`] which implements [`Default`].
    #[must_use]
    pub fn register_actor<F>(self) -> Self
    where
        F: ActorFactory<R> + Default,
        ActorEnvelope<R, F::Actor>: HandleBy<R, F::Actor>,
    {
        self.register(F::default())
    }

    /// Registers an actor with a custom factory.
    ///
    /// # Panics
    ///
    /// Panics if the actor is already registered.
    #[must_use]
    pub fn register<F>(self, registration: F) -> Self
    where
        F: ActorRegistration<R>,
        ActorEnvelope<R, FactoryActor<R, F::ActorFactory>>:
            HandleBy<R, FactoryActor<R, F::ActorFactory>>,
    {
        self.register_with_parameters(registration.into_params())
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
