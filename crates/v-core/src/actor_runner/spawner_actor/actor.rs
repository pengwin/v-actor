use v_core_runtime::{LocalSpawner, Runtime};

use crate::{actor::Actor, message::MessageHandler, virtual_actor::ActorName};

use super::{
    actor_factory::ActorSpawnerFactory, messages::SpawnActorMessage, types::Spawner,
    virtual_actor::VirtualActorSpawner,
};

pub struct ActorSpawner<R: Runtime> {
    spawner: Spawner<R>,
}

impl<R> Actor<R> for ActorSpawner<R>
where
    R: Runtime,
{
    type VirtualActor = VirtualActorSpawner;
    type Factory = ActorSpawnerFactory<R>;

    fn name() -> ActorName {
        stringify!(LocalActorSpawner)
    }
}

impl<R> ActorSpawner<R>
where
    R: Runtime,
{
    pub(super) fn new(spawner: &Spawner<R>) -> Self {
        Self {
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
