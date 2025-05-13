use v_async_runtime::{AsyncRuntime, LocalSpawner};

use crate::{
    actor::{Actor, ActorWithId},
    actor_handle::ActorTaskJoinHandle,
    context::{ActorContext, MessageContext},
    executor::ExecutorName,
    message::MessageHandler,
    virtual_actor::{ActorName, name_literal},
};

use super::{messages::SpawnActorMessage, types::Spawner, virtual_actor::VirtualActorSpawner};

pub struct ActorSpawner {
    executor_name: ExecutorName,
    spawner: Spawner,
}

impl Actor for ActorSpawner
where
    
{
    type VirtualActor = VirtualActorSpawner;

    fn name() -> ActorName {
        static ACTOR_NAME: ActorName = name_literal!(stringify!(ActorSpawner));
        ACTOR_NAME.clone()
    }
}

impl ActorWithId< ExecutorName> for ActorSpawner
where
    
{
    fn id(&self) -> &ExecutorName {
        &self.executor_name
    }
}

impl ActorSpawner
where
    
{
    pub(super) fn new(executor_name: &ExecutorName, spawner: &Spawner) -> Self {
        Self {
            executor_name: executor_name.clone(),
            spawner: spawner.clone(),
        }
    }
}

impl MessageHandler< SpawnActorMessage> for ActorSpawner
where
    
{
    async fn handle(
        &mut self,
        message: MessageContext< SpawnActorMessage>,
        _: &ActorContext< Self::VirtualActor>,
    ) -> <SpawnActorMessage as crate::message::Message>::Result {
        let task_handle = self.spawner.spawn_local(async move {
            let mut runner = message.message.runner;
            runner.run().await
        });

        Ok(ActorTaskJoinHandle::new(task_handle))
    }
}
