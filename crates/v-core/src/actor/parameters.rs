use std::{sync::Arc, time::Duration};

use crate::{
    actor::ActorEnvelope, message::HandleBy, placement::ActorPlacementStrategy,
    runtime::RuntimeRef, utils::BoxedSendFuture, virtual_actor::VirtualActor,
};

use super::{Actor, ActorFactory, ActorFactoryError, ActorId, FactoryVirtualActor, Lifetime};

/// Parameters for an actor.
pub struct ActorParameters {
    /// The desired size of the mailbox for the actor.
    pub mailbox_size: usize,
    /// How long the instances live: collected when idle, or pinned until stopped.
    pub lifetime: Lifetime,
    /// Graceful shutdown timeout
    /// period to wait for graceful shutdown before forcefully terminating the actor.
    pub graceful_shutdown_timeout: Duration,
    /// Shutdown timeout
    /// period to wait for shutdown before forcefully terminating the actor.
    pub shutdown_timeout: Duration,
}

impl Clone for ActorParameters {
    fn clone(&self) -> Self {
        Self {
            mailbox_size: self.mailbox_size,
            lifetime: self.lifetime,
            graceful_shutdown_timeout: self.graceful_shutdown_timeout,
            shutdown_timeout: self.shutdown_timeout,
        }
    }
}

impl Default for ActorParameters {
    fn default() -> Self {
        Self {
            mailbox_size: 65535,
            lifetime: Lifetime::DEFAULT,
            graceful_shutdown_timeout: Duration::from_secs(60),
            shutdown_timeout: Duration::from_secs(60),
        }
    }
}

impl ActorParameters {
    /// These parameters with instances that live until stopped ([`Lifetime::Pinned`]).
    #[must_use]
    pub const fn pinned(mut self) -> Self {
        self.lifetime = Lifetime::Pinned;
        self
    }

    /// These parameters with instances collected after `idle_timeout` without messages,
    /// checked every `gc_period` ([`Lifetime::Collected`]).
    #[must_use]
    pub const fn collected(mut self, idle_timeout: Duration, gc_period: Duration) -> Self {
        self.lifetime = Lifetime::Collected {
            idle_timeout,
            gc_period,
        };
        self
    }
}

/// Parameters for an actor runner.
pub struct ActorRunnerParameters<F>
where
    F: ActorFactory,
    ActorEnvelope<F::Actor>: HandleBy<F::Actor>,
{
    /// The parameters for the actor.
    pub parameters: ActorParameters,
    /// Placement strategy
    pub placement_strategy: Option<Arc<dyn ActorPlacementStrategy<FactoryVirtualActor<F>>>>,
    /// The factory used to create the actor.
    pub factory: F,
}

impl<F> ActorRunnerParameters<F>
where
    F: ActorFactory,
    ActorEnvelope<F::Actor>: HandleBy<F::Actor>,
{
    /// Create a new [`ActorRunnerParameters`]
    pub fn new(parameters: ActorParameters, factory: F) -> Self {
        Self {
            parameters,
            placement_strategy: None,
            factory,
        }
    }

    /// Constructs a new [`ActorRunnerParameters`] with provided placement strategy
    #[must_use]
    pub fn with_placement_strategy<S>(mut self, placement_strategy: S) -> Self
    where
        S: ActorPlacementStrategy<FactoryVirtualActor<F>> + 'static,
    {
        self.placement_strategy = Some(Arc::new(placement_strategy));
        self
    }

    /// constructs a new [`ActorRunnerParameters`] without any specified placement strategy
    #[must_use]
    pub fn without_placement_strategy(mut self) -> Self {
        self.placement_strategy = None;
        self
    }
}

impl<F> Clone for ActorRunnerParameters<F>
where
    F: ActorFactory,
    ActorEnvelope<F::Actor>: HandleBy<F::Actor>,
{
    fn clone(&self) -> Self {
        Self {
            placement_strategy: self.placement_strategy.clone(),
            parameters: self.parameters.clone(),
            factory: self.factory.clone(),
        }
    }
}

impl<F> From<F> for ActorRunnerParameters<F>
where
    F: ActorFactory,
    ActorEnvelope<F::Actor>: HandleBy<F::Actor>,
{
    fn from(value: F) -> Self {
        Self::new(value.parameters(), value)
    }
}

type ArcDynAsyncResultFactory<LA> = Arc<
    dyn Fn(ActorId<LA>, &RuntimeRef) -> BoxedSendFuture<'static, Result<LA, ActorFactoryError>>
        + Send
        + Sync
        + 'static,
>;

impl<LA, F, FA> From<F> for ActorRunnerParameters<ArcDynAsyncResultFactory<LA>>
where
    LA: Actor,
    <<LA as Actor>::VirtualActor as VirtualActor>::Envelope: HandleBy<LA>,
    F: Fn(ActorId<LA>, &RuntimeRef) -> FA + Send + Sync + 'static,
    FA: Future<Output = Result<LA, ActorFactoryError>> + Send + 'static,
{
    fn from(value: F) -> Self {
        let factory: ArcDynAsyncResultFactory<LA> =
            Arc::new(move |id, ctx| Box::pin(value(id, ctx)));
        Self::new(factory.parameters(), factory)
    }
}

type ArcDynFactory<LA> = Arc<dyn Fn(ActorId<LA>) -> LA + Send + Sync>;

impl<LA, F> From<F> for ActorRunnerParameters<ArcDynFactory<LA>>
where
    LA: Actor,
    <<LA as Actor>::VirtualActor as VirtualActor>::Envelope: HandleBy<LA>,
    F: Fn(ActorId<LA>) -> LA + Send + Sync + 'static,
{
    fn from(value: F) -> Self {
        let factory: ArcDynFactory<LA> = Arc::new(value);
        Self::new(factory.parameters(), factory)
    }
}
