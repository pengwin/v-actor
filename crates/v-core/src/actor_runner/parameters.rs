use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{Actor, ActorEnvelope, ActorFactoryType, ActorId, DefaultActorFactory},
    message::HandleBy,
};

/// Parameters for an actor runner.
pub struct ActorRunnerParameters<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    /// The desired size of the mailbox for the actor.
    pub mailbox_size: usize,
    /// The factory used to create the actor.
    pub factory: ActorFactoryType<R, LA>,
}

impl<R, LA> ActorRunnerParameters<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    /// Creates a new `ActorRunnerParameters` with the specified parameters.
    pub const fn new(mailbox_size: usize, factory: ActorFactoryType<R, LA>) -> Self {
        Self {
            mailbox_size,
            factory,
        }
    }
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
            mailbox_size: 65535,
            factory: DefaultActorFactory::default(),
        }
    }
}
