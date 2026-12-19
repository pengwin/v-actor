use v_core::{
    actor::{
        Actor, ActorEnvelope, ActorFactory, ActorFactoryError, ActorId, ActorRunnerParameters,
        FactoryActor, FactoryVirtualActor, Lifetime,
    },
    executor::ExecutorName,
    message::HandleBy,
    placement::ActorPlacementStrategy,
    registry::RegistryBuilder,
    runtime::RuntimeRef,
    transport::ServerTransport,
    virtual_actor::VirtualActor,
};

use crate::{
    actors::gc::ActorRegistryBuilderExt, builder::node_builder::NodeBuilder,
    on_activation::RegisterGcCallback,
};

use super::runtime_builder::RUNTIME_EXECUTOR_NAME;

/// Registry builder for an actor
pub struct ActorRegistryBuilder<S: ServerTransport> {
    executor_name: ExecutorName,
    registry: RegistryBuilder,
    node_builder: NodeBuilder<S>,
}

impl<S: ServerTransport> ActorRegistryBuilder<S> {
    /// Create a new [`ActorRegistryBuilder`]
    #[must_use]
    pub fn new(
        executor_name: &ExecutorName,
        registry: RegistryBuilder,
        node_builder: NodeBuilder<S>,
    ) -> Self {
        Self {
            executor_name: executor_name.clone(),
            registry,
            node_builder,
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
        T: Into<ActorRunnerParameters<F>>,
        F: ActorFactory,
        ActorEnvelope<FactoryActor<F>>: HandleBy<FactoryActor<F>>,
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
        LA: Actor,
        <<LA as Actor>::VirtualActor as VirtualActor>::Envelope: HandleBy<LA>,
        F: Fn(ActorId<LA>, &RuntimeRef) -> FA + Send + Sync + 'static,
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
        T: Into<ActorRunnerParameters<F>>,
        F: ActorFactory,
        P: ActorPlacementStrategy<FactoryVirtualActor<F>> + 'static,
        ActorEnvelope<FactoryActor<F>>: HandleBy<FactoryActor<F>>,
    {
        let params: ActorRunnerParameters<F> = registration.into();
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
        T: Into<ActorRunnerParameters<F>>,
        F: ActorFactory,
        ActorEnvelope<FactoryActor<F>>: HandleBy<FactoryActor<F>>,
    {
        let params: ActorRunnerParameters<F> = registration.into();
        let params = params.without_placement_strategy();
        self.register_with_parameters(params)
    }

    /// Registers an actor with a custom parameters.
    ///
    /// # Panics
    ///
    /// Panics if the actor is already registered.
    #[must_use]
    fn register_with_parameters<F>(mut self, params: ActorRunnerParameters<F>) -> Self
    where
        F: ActorFactory,
        ActorEnvelope<F::Actor>: HandleBy<F::Actor>,
    {
        // Only collected actors are tracked: a pinned type has no garbage collector to tell.
        let on_activation = match params.parameters.lifetime {
            Lifetime::Collected { .. } => {
                RegisterGcCallback::<FactoryVirtualActor<F>>::default().into()
            }
            Lifetime::Pinned => None,
        };
        self.node_builder.register_actor::<F>();
        self.registry = self
            .registry
            .register_gc(RUNTIME_EXECUTOR_NAME.clone(), &params)
            .register_with_parameters::<F, _>(self.executor_name.clone(), params, on_activation);

        self
    }
}

#[allow(clippy::from_over_into)]
impl<S: ServerTransport> Into<(RegistryBuilder, NodeBuilder<S>)> for ActorRegistryBuilder<S> {
    fn into(self) -> (RegistryBuilder, NodeBuilder<S>) {
        (self.registry, self.node_builder)
    }
}
