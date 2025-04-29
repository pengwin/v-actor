use std::{marker::PhantomData, time::Duration};

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{ActorEnvelope, ActorId},
    context::Context,
    message::HandleBy,
};

use super::ActorFactory;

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
            factory,
        }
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
            parameters: self.parameters.clone(),
            factory: self.factory.clone(),
        }
    }
}

impl<R, F> ActorFactory<R> for ActorRunnerParameters<R, F>
where
    R: AsyncRuntime,
    F: ActorFactory<R>,
    ActorEnvelope<R, F::Actor>: HandleBy<R, F::Actor>,
{
    type Actor = F::Actor;

    async fn create(
        &self,
        id: ActorId<R, Self::Actor>,
        ctx: &Context<R>,
    ) -> Result<Self::Actor, super::ActorFactoryError> {
        self.factory.create(id, ctx).await
    }
}
