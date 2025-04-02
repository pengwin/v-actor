use crate::actor::{ActorFactory, LocalActorId};

use super::{Runtime, actor::ActorSpawner, types::Spawner};

pub struct ActorSpawnerFactory<R: Runtime> {
    spawner: Spawner<R>,
}

impl<R> ActorSpawnerFactory<R>
where
    R: Runtime,
{
    pub fn new(spawner: &Spawner<R>) -> Self {
        Self {
            spawner: spawner.clone(),
        }
    }
}

impl<R> Clone for ActorSpawnerFactory<R>
where
    R: Runtime,
{
    fn clone(&self) -> Self {
        Self {
            spawner: self.spawner.clone(),
        }
    }
}

impl<R> ActorFactory<R> for ActorSpawnerFactory<R>
where
    R: Runtime,
{
    type Actor = ActorSpawner<R>;

    async fn create(&self, (): LocalActorId<R, Self::Actor>) -> Self::Actor {
        ActorSpawner::new(&self.spawner)
    }
}
