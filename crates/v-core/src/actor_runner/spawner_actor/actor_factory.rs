use crate::{
    actor::{ActorFactory, ActorFactoryError, ActorId},
    context::ActorExecutionContext,
};

use super::{actor::ActorSpawner, types::Spawner};

pub struct ActorSpawnerFactory {
    spawner: Spawner,
}

impl ActorSpawnerFactory {
    pub fn new(spawner: &Spawner) -> Self {
        Self {
            spawner: spawner.clone(),
        }
    }
}

impl Clone for ActorSpawnerFactory {
    fn clone(&self) -> Self {
        Self {
            spawner: self.spawner.clone(),
        }
    }
}

impl ActorFactory for ActorSpawnerFactory {
    type Actor = ActorSpawner;

    async fn create(
        &self,
        id: ActorId<Self::Actor>,
        _: &ActorExecutionContext,
    ) -> Result<Self::Actor, ActorFactoryError> {
        Ok(ActorSpawner::new(&id, &self.spawner))
    }
}
