use std::{marker::PhantomData, sync::Arc, time::Duration};

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::ActorEnvelope, context::Context, message::HandleBy, placement::ActorPlacementStrategy,
    utils::BoxedSendFuture, virtual_actor::VirtualActor,
};

use super::{Actor, ActorFactory, ActorFactoryError, ActorId, FactoryVirtualActor};

/// Parameters for an actor.
pub struct ActorParameters {
    /// The desired size of the mailbox for the actor.
    pub mailbox_size: usize,
    /// Idle timeout
    /// period of time the actor will wait for a message before shutting down.
    pub idle_timeout: Option<Duration>,
    /// Garbage collection check period
    /// period of time garbage collection actor will check state of this actor
    /// if None it won't be scheduled.
    pub gc_period: Option<Duration>,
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
            idle_timeout: self.idle_timeout,
            gc_period: self.gc_period,
            graceful_shutdown_timeout: self.graceful_shutdown_timeout,
            shutdown_timeout: self.shutdown_timeout,
        }
    }
}

impl Default for ActorParameters {
    fn default() -> Self {
        Self {
            mailbox_size: 65535,
            idle_timeout: Some(Duration::from_secs(60)),
            gc_period: Some(Duration::from_millis(100)),
            graceful_shutdown_timeout: Duration::from_secs(60),
            shutdown_timeout: Duration::from_secs(60),
        }
    }
}

/// Parameters for an actor runner.
pub struct ActorRunnerParameters< F>
where
    
    F: ActorFactory,
    ActorEnvelope< F::Actor>: HandleBy< F::Actor>,
{
    /// The parameters for the actor.
    pub parameters: ActorParameters,
    /// Placement strategy
    pub placement_strategy: Option<Arc<dyn ActorPlacementStrategy< FactoryVirtualActor< F>>>>,
    /// The factory used to create the actor.
    pub factory: F,
}

impl< F> ActorRunnerParameters< F>
where
    
    F: ActorFactory,
    ActorEnvelope< F::Actor>: HandleBy< F::Actor>,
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
        S: ActorPlacementStrategy< FactoryVirtualActor< F>> + 'static,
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

    pub(crate) const fn mailbox_size(&self) -> usize {
        self.parameters.mailbox_size
    }
}

impl< F> Clone for ActorRunnerParameters< F>
where
    
    F: ActorFactory,
    ActorEnvelope< F::Actor>: HandleBy< F::Actor>,
{
    fn clone(&self) -> Self {
        Self {
            
            placement_strategy: self.placement_strategy.clone(),
            parameters: self.parameters.clone(),
            factory: self.factory.clone(),
        }
    }
}

impl< F> From<F> for ActorRunnerParameters< F>
where
    
    F: ActorFactory,
    ActorEnvelope< F::Actor>: HandleBy< F::Actor>,
{
    fn from(value: F) -> Self {
        Self::new(value.parameters(), value)
    }
}

type ArcDynAsyncResultFactory< LA> = Arc<
    dyn Fn(ActorId< LA>, &Context) -> BoxedSendFuture<'static, Result<LA, ActorFactoryError>>
        + Send
        + Sync
        + 'static,
>;

impl< LA, F, FA> From<F> for ActorRunnerParameters< ArcDynAsyncResultFactory< LA>>
where
    
    LA: Actor,
    <<LA as Actor>::VirtualActor as VirtualActor>::Envelope: HandleBy< LA>,
    F: Fn(ActorId< LA>, &Context) -> FA + Send + Sync + 'static,
    FA: Future<Output = Result<LA, ActorFactoryError>> + Send + 'static,
{
    fn from(value: F) -> Self {
        let factory: ArcDynAsyncResultFactory< LA> =
            Arc::new(move |id, ctx| Box::pin(value(id, ctx)));
        Self::new(factory.parameters(), factory)
    }
}

type ArcDynFactory< LA> = Arc<dyn Fn(ActorId< LA>) -> LA + Send + Sync>;

impl< LA, F> From<F> for ActorRunnerParameters< ArcDynFactory< LA>>
where
    
    LA: Actor,
    <<LA as Actor>::VirtualActor as VirtualActor>::Envelope: HandleBy< LA>,
    F: Fn(ActorId< LA>) -> LA + Send + Sync + 'static,
{
    fn from(value: F) -> Self {
        let factory: ArcDynFactory< LA> = Arc::new(value);
        Self::new(factory.parameters(), factory)
    }
}
