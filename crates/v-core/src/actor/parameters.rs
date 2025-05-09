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
pub struct ActorRunnerParameters<R, F>
where
    R: AsyncRuntime,
    F: ActorFactory<R>,
    ActorEnvelope<R, F::Actor>: HandleBy<R, F::Actor>,
{
    _r: PhantomData<fn(R) -> R>,
    /// The parameters for the actor.
    pub parameters: ActorParameters,
    /// Placement strategy
    pub placement_strategy: Option<Arc<dyn ActorPlacementStrategy<R, FactoryVirtualActor<R, F>>>>,
    /// The factory used to create the actor.
    pub factory: F,
}

impl<R, F> ActorRunnerParameters<R, F>
where
    R: AsyncRuntime,
    F: ActorFactory<R>,
    ActorEnvelope<R, F::Actor>: HandleBy<R, F::Actor>,
{
    /// Create a new [`ActorRunnerParameters`]
    pub fn new(parameters: ActorParameters, factory: F) -> Self {
        Self {
            _r: PhantomData,
            parameters,
            placement_strategy: None,
            factory,
        }
    }

    /// Constructs a new [`ActorRunnerParameters`] with provided placement strategy
    #[must_use]
    pub fn with_placement_strategy<S>(mut self, placement_strategy: S) -> Self
    where
        S: ActorPlacementStrategy<R, FactoryVirtualActor<R, F>> + 'static,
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

impl<R, F> Clone for ActorRunnerParameters<R, F>
where
    R: AsyncRuntime,
    F: ActorFactory<R>,
    ActorEnvelope<R, F::Actor>: HandleBy<R, F::Actor>,
{
    fn clone(&self) -> Self {
        Self {
            _r: PhantomData,
            placement_strategy: self.placement_strategy.clone(),
            parameters: self.parameters.clone(),
            factory: self.factory.clone(),
        }
    }
}

impl<R, F> From<F> for ActorRunnerParameters<R, F>
where
    R: AsyncRuntime,
    F: ActorFactory<R>,
    ActorEnvelope<R, F::Actor>: HandleBy<R, F::Actor>,
{
    fn from(value: F) -> Self {
        Self::new(value.parameters(), value)
    }
}

type ArcDynAsyncResultFactory<R, LA> = Arc<
    dyn Fn(ActorId<R, LA>, &Context<R>) -> BoxedSendFuture<'static, Result<LA, ActorFactoryError>>
        + Send
        + Sync
        + 'static,
>;

impl<R, LA, F, FA> From<F> for ActorRunnerParameters<R, ArcDynAsyncResultFactory<R, LA>>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    <<LA as Actor<R>>::VirtualActor as VirtualActor>::Envelope<R>: HandleBy<R, LA>,
    F: Fn(ActorId<R, LA>, &Context<R>) -> FA + Send + Sync + 'static,
    FA: Future<Output = Result<LA, ActorFactoryError>> + Send + 'static,
{
    fn from(value: F) -> Self {
        let factory: ArcDynAsyncResultFactory<R, LA> =
            Arc::new(move |id, ctx| Box::pin(value(id, ctx)));
        Self::new(factory.parameters(), factory)
    }
}

type ArcDynFactory<R, LA> = Arc<dyn Fn(ActorId<R, LA>) -> LA + Send + Sync>;

impl<R, LA, F> From<F> for ActorRunnerParameters<R, ArcDynFactory<R, LA>>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    <<LA as Actor<R>>::VirtualActor as VirtualActor>::Envelope<R>: HandleBy<R, LA>,
    F: Fn(ActorId<R, LA>) -> LA + Send + Sync + 'static,
{
    fn from(value: F) -> Self {
        let factory: ArcDynFactory<R, LA> = Arc::new(value);
        Self::new(factory.parameters(), factory)
    }
}
