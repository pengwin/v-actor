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

pub struct ActorSpawner<R: AsyncRuntime> {
    executor_name: ExecutorName,
    spawner: Spawner<R>,
}

impl<R> Actor<R> for ActorSpawner<R>
where
    R: AsyncRuntime,
{
    type VirtualActor = VirtualActorSpawner;

    fn name() -> ActorName {
        static ACTOR_NAME: ActorName = name_literal!(stringify!(ActorSpawner));
        ACTOR_NAME.clone()
    }
}

impl<R> ActorWithId<R, ExecutorName> for ActorSpawner<R>
where
    R: AsyncRuntime,
{
    fn id(&self) -> &ExecutorName {
        &self.executor_name
    }
}

impl<R> ActorSpawner<R>
where
    R: AsyncRuntime,
{
    pub(super) fn new(executor_name: &ExecutorName, spawner: &Spawner<R>) -> Self {
        Self {
            executor_name: executor_name.clone(),
            spawner: spawner.clone(),
        }
    }
}

impl<R> MessageHandler<R, SpawnActorMessage<R>> for ActorSpawner<R>
where
    R: AsyncRuntime,
{
    async fn handle(
        &mut self,
        message: MessageContext<R, SpawnActorMessage<R>>,
        _: &ActorContext<R, Self::VirtualActor>,
    ) -> <SpawnActorMessage<R> as crate::message::Message>::Result {
        let task_handle = self.spawner.spawn_local(async move {
            let mut runner = message.message.runner;
            runner.run().await
        });

        Ok(ActorTaskJoinHandle::new(task_handle))
    }
}
