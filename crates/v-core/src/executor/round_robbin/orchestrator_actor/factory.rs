use std::sync::Arc;

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{ActorFactory, ActorFactoryError, ActorId},
    context::Context,
    executor::ExecutorHandle,
};

use super::actor::RoundRobbinOrchestrator;

pub struct RoundRobbinOrchestratorFactory<R: AsyncRuntime> {
    executors: Arc<[ExecutorHandle<R>]>,
}

impl<R> RoundRobbinOrchestratorFactory<R>
where
    R: AsyncRuntime,
{
    pub fn new(executors: Vec<ExecutorHandle<R>>) -> Self {
        Self {
            executors: executors.into(),
        }
    }
}

impl<R> Clone for RoundRobbinOrchestratorFactory<R>
where
    R: AsyncRuntime,
{
    fn clone(&self) -> Self {
        Self {
            executors: self.executors.clone(),
        }
    }
}

impl<R> ActorFactory<R> for RoundRobbinOrchestratorFactory<R>
where
    R: AsyncRuntime,
{
    type Actor = RoundRobbinOrchestrator<R>;

    async fn create(
        &self,
        id: ActorId<R, Self::Actor>,
        _: &Context<R>,
    ) -> Result<Self::Actor, ActorFactoryError> {
        Ok(RoundRobbinOrchestrator::new(&id, &self.executors))
    }
}
