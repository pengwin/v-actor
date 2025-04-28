use std::time::Duration;

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{Actor, ActorEnvelope, ActorFactoryType, ActorId, DefaultActorFactory},
    message::HandleBy,
};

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
pub struct ActorRunnerParameters<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    /// The parameters for the actor.
    pub parameters: ActorParameters,
    /// The factory used to create the actor.
    pub factory: ActorFactoryType<R, LA>,
}

impl<R, LA> Default for ActorRunnerParameters<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R, Factory = DefaultActorFactory<R, LA>> + Default,
    ActorId<R, LA>: Default,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    fn default() -> Self {
        Self {
            parameters: ActorParameters::default(),
            factory: DefaultActorFactory::default(),
        }
    }
}

impl<R, LA> ActorRunnerParameters<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    pub(crate) const fn mailbox_size(&self) -> usize {
        self.parameters.mailbox_size
    }
}

impl<R, LA> Clone for ActorRunnerParameters<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    fn clone(&self) -> Self {
        Self {
            parameters: self.parameters.clone(),
            factory: self.factory.clone(),
        }
    }
}
