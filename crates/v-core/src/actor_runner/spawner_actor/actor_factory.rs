use crate::{
    actor::{ActorFactory, ActorId},
    context::ActorContext,
};

use super::{AsyncRuntime, actor::ActorSpawner, types::Spawner};

pub struct ActorSpawnerFactory<R: AsyncRuntime> {
    spawner: Spawner<R>,
}

impl<R> ActorSpawnerFactory<R>
where
    R: AsyncRuntime,
{
    pub fn new(spawner: &Spawner<R>) -> Self {
        Self {
            spawner: spawner.clone(),
        }
    }
}

impl<R> Clone for ActorSpawnerFactory<R>
where
    R: AsyncRuntime,
{
    fn clone(&self) -> Self {
        Self {
            spawner: self.spawner.clone(),
        }
    }
}

impl<R> ActorFactory<R> for ActorSpawnerFactory<R>
where
    R: AsyncRuntime,
{
    type Actor = ActorSpawner<R>;

    async fn create(&self, id: ActorId<R, Self::Actor>, _: &ActorContext<R>) -> Self::Actor {
        ActorSpawner::new(&id, &self.spawner)
    }
}
