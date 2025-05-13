use std::sync::Arc;

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{ActorFactory, ActorFactoryError, ActorId},
    context::Context,
    executor::ExecutorHandle,
};

use super::actor::RoundRobbinOrchestrator;

pub struct RoundRobbinOrchestratorFactory {
    executors: Arc<[ExecutorHandle]>,
}

impl RoundRobbinOrchestratorFactory
where
    
{
    pub fn new(executors: Vec<ExecutorHandle>) -> Self {
        Self {
            executors: executors.into(),
        }
    }
}

impl Clone for RoundRobbinOrchestratorFactory
where
    
{
    fn clone(&self) -> Self {
        Self {
            executors: self.executors.clone(),
        }
    }
}

impl ActorFactory for RoundRobbinOrchestratorFactory
where
    
{
    type Actor = RoundRobbinOrchestrator;

    async fn create(
        &self,
        id: ActorId< Self::Actor>,
        _: &Context,
    ) -> Result<Self::Actor, ActorFactoryError> {
        Ok(RoundRobbinOrchestrator::new(&id, &self.executors))
    }
}
