use std::sync::Arc;

use crate::{
    actor::{ActorFactory, ActorFactoryError, ActorId},
    context::ActorExecutionContext,
    executor::ExecutorHandle,
};

use super::actor::RoundRobbinOrchestrator;

pub struct RoundRobbinOrchestratorFactory {
    executors: Arc<[ExecutorHandle]>,
}

impl RoundRobbinOrchestratorFactory {
    pub fn new(executors: Vec<ExecutorHandle>) -> Self {
        Self {
            executors: executors.into(),
        }
    }
}

impl Clone for RoundRobbinOrchestratorFactory {
    fn clone(&self) -> Self {
        Self {
            executors: self.executors.clone(),
        }
    }
}

impl ActorFactory for RoundRobbinOrchestratorFactory {
    type Actor = RoundRobbinOrchestrator;

    async fn create(
        &self,
        id: ActorId<Self::Actor>,
        _: &ActorExecutionContext,
    ) -> Result<Self::Actor, ActorFactoryError> {
        Ok(RoundRobbinOrchestrator::new(&id, &self.executors))
    }
}
