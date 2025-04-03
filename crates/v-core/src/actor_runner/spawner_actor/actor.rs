use v_core_runtime::{LocalSpawner, Runtime};

use crate::{
    actor::{Actor, ActorWithId},
    message::MessageHandler,
    virtual_actor::ActorName,
};

use super::{
    actor_factory::ActorSpawnerFactory, messages::SpawnActorMessage, types::Spawner,
    virtual_actor::VirtualActorSpawner,
};

pub struct ActorSpawner<R: Runtime> {
    executor_name: String,
    spawner: Spawner<R>,
}

impl<R> Actor<R> for ActorSpawner<R>
where
    R: Runtime,
{
    type VirtualActor = VirtualActorSpawner;
    type Factory = ActorSpawnerFactory<R>;

    fn name() -> ActorName {
        stringify!(ActorSpawner)
    }
}

impl<R> ActorWithId<R, String> for ActorSpawner<R>
where
    R: Runtime,
{
    fn id(&self) -> &String {
        &self.executor_name
    }
}

impl<R> ActorSpawner<R>
where
    R: Runtime,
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
    R: Runtime,
{
    async fn handle(
        &mut self,
        message: SpawnActorMessage<R>,
    ) -> <SpawnActorMessage<R> as crate::message::Message>::Result {
        self.spawner.spawn_local(async move {
            let mut package = message.runner;
            package.run().await
        })
    }
}
