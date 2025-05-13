use std::fmt::Debug;

use v_async_runtime::AsyncRuntime;

use crate::{
    actor_handle::ActorTaskJoinHandle,
    actor_runner::runner_trait::VirtualActorRunner,
    executor::ActorSpawnError,
    message::{Message, MessageName, name_literal},
    virtual_actor::{ActorName, VirtualActor},
};

pub struct SpawnActorMessage
where
    
{
    pub(super) actor_name: ActorName,
    pub(super) runner: Box<dyn VirtualActorRunner>,
}

impl SpawnActorMessage
where
    
{
    pub fn new<A: VirtualActor>(runner: Box<dyn VirtualActorRunner>) -> Self {
        Self {
            actor_name: A::name(),
            runner,
        }
    }
}

impl Message for SpawnActorMessage
where
    
{
    type Result = Result<ActorTaskJoinHandle, ActorSpawnError>;

    fn name() -> crate::message::MessageName {
        static MESSAGE_NAME: MessageName = name_literal!(stringify!(SpawnActorMessage));
        MESSAGE_NAME.clone()
    }
}

impl Debug for SpawnActorMessage
where
    
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpawnActorMessage")
            .field("actor_name", &self.actor_name)
            .finish_non_exhaustive()
    }
}
