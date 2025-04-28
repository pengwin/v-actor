use v_async_runtime::{AsyncRuntime, LocalSpawner};

use crate::{
    actor::{Actor, ActorWithId},
    actor_handle::ActorTaskJoinHandle,
    context::ActorContext,
    message::MessageHandler,
    virtual_actor::ActorName,
};

use super::{
    actor_factory::ActorSpawnerFactory, messages::SpawnActorMessage, types::Spawner,
    virtual_actor::VirtualActorSpawner,
};

pub struct ActorSpawner<R: AsyncRuntime> {
    executor_name: String,
    spawner: Spawner<R>,
}

impl<R> Actor<R> for ActorSpawner<R>
where
    R: AsyncRuntime,
{
    type VirtualActor = VirtualActorSpawner;
    type Factory = ActorSpawnerFactory<R>;

    fn name() -> ActorName {
        static ACTOR_NAME: ActorName = ActorName(arcstr::literal!(stringify!(ActorSpawner)));
        ACTOR_NAME.clone()
    }
}

impl<R> ActorWithId<R, String> for ActorSpawner<R>
where
    R: AsyncRuntime,
{
    fn id(&self) -> &String {
        &self.executor_name
    }
}

impl<R> ActorSpawner<R>
where
    R: AsyncRuntime,
{
    pub(super) fn new(executor_name: &str, spawner: &Spawner<R>) -> Self {
        Self {
            executor_name: executor_name.to_string(),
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
        message: SpawnActorMessage<R>,
        _: &ActorContext<R, Self::VirtualActor>,
    ) -> <SpawnActorMessage<R> as crate::message::Message>::Result {
        let task_handle = self.spawner.spawn_local(async move {
            let mut runner = message.runner;
            runner.run().await
        });

        ActorTaskJoinHandle::new(task_handle)
    }
}
