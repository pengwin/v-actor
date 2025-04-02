use v_core_runtime::Runtime;

use crate::{
    actor::{Actor, DefaultActorFactory, LocalActorEnvelope, LocalActorFactoryType, LocalActorId},
    message::HandleBy,
};

/// Parameters for an actor runner.
pub struct ActorRunnerParameters<R, LA>
where
    R: Runtime,
    LA: Actor<R>,
    LocalActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    /// The desired size of the mailbox for the actor.
    pub mailbox_size: usize,
    /// The factory used to create the actor.
    pub factory: LocalActorFactoryType<R, LA>,
}

impl<R, LA> ActorRunnerParameters<R, LA>
where
    R: Runtime,
    LA: Actor<R>,
    LocalActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    /// Creates a new `ActorRunnerParameters` with the specified parameters.
    pub const fn new(mailbox_size: usize, factory: LocalActorFactoryType<R, LA>) -> Self {
        Self {
            mailbox_size,
            factory,
        }
    }
}

impl<R, LA> Default for ActorRunnerParameters<R, LA>
where
    R: Runtime,
    LA: Actor<R, Factory = DefaultActorFactory<R, LA>> + Default,
    LocalActorId<R, LA>: Default,
    LocalActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    fn default() -> Self {
        Self {
            mailbox_size: 65535,
            factory: DefaultActorFactory::default(),
        }
    }
}
