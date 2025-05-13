use crate::{
    actor::{ActorFactory, ActorFactoryError, ActorId},
    context::Context,
};

use super::{AsyncRuntime, actor::ActorSpawner, types::Spawner};

pub struct ActorSpawnerFactory {
    spawner: Spawner,
}

impl ActorSpawnerFactory
where
    
{
    pub fn new(spawner: &Spawner) -> Self {
        Self {
            spawner: spawner.clone(),
        }
    }
}

impl Clone for ActorSpawnerFactory
where
    
{
    fn clone(&self) -> Self {
        Self {
            spawner: self.spawner.clone(),
        }
    }
}

impl ActorFactory for ActorSpawnerFactory
where
    
{
    type Actor = ActorSpawner;

    async fn create(
        &self,
        id: ActorId< Self::Actor>,
        _: &Context,
    ) -> Result<Self::Actor, ActorFactoryError> {
        Ok(ActorSpawner::new(&id, &self.spawner))
    }
}
