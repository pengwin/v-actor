use std::fmt::Debug;

use crate::{
    actor_handle::ActorTaskJoinHandle,
    actor_task::task_trait::VirtualActorTask,
    executor::ActorSpawnError,
    message::{Message, MessageName, name_literal},
    virtual_actor::{ActorName, VirtualActor},
};

pub struct SpawnActorMessage {
    pub(super) actor_name: ActorName,
    pub(super) runner: Box<dyn VirtualActorTask>,
}

impl SpawnActorMessage {
    pub fn new<A: VirtualActor>(runner: Box<dyn VirtualActorTask>) -> Self {
        Self {
            actor_name: A::name(),
            runner,
        }
    }
}

impl Message for SpawnActorMessage {
    type Result = Result<ActorTaskJoinHandle, ActorSpawnError>;

    fn name() -> crate::message::MessageName {
        static MESSAGE_NAME: MessageName = name_literal!(stringify!(SpawnActorMessage));
        MESSAGE_NAME.clone()
    }
}

impl Debug for SpawnActorMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpawnActorMessage")
            .field("actor_name", &self.actor_name)
            .finish_non_exhaustive()
    }
}
