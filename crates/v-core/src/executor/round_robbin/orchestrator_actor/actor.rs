use std::sync::Arc;

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{Actor, ActorWithId},
    actor_runner::{SpawnActorMessage, VirtualActorSpawner},
    context::ActorContext,
    executor::{ExecutorHandle, ExecutorName},
    message::{Message, MessageHandler},
    virtual_actor::{ActorName, name_literal},
};

pub struct RoundRobbinOrchestrator<R: AsyncRuntime> {
    executor_name: ExecutorName,
    executors: Arc<[ExecutorHandle<R>]>,
    next_index: usize,
}

impl<R> Actor<R> for RoundRobbinOrchestrator<R>
where
    R: AsyncRuntime,
{
    type VirtualActor = VirtualActorSpawner;

    fn name() -> ActorName {
        static ACTOR_NAME: ActorName = name_literal!(stringify!(RoundRobbinOrchestrator));
        ACTOR_NAME.clone()
    }
}

impl<R> ActorWithId<R, ExecutorName> for RoundRobbinOrchestrator<R>
where
    R: AsyncRuntime,
{
    fn id(&self) -> &ExecutorName {
        &self.executor_name
    }
}

impl<R> RoundRobbinOrchestrator<R>
where
    R: AsyncRuntime,
{
    pub(super) fn new(executor_name: &ExecutorName, executors: &Arc<[ExecutorHandle<R>]>) -> Self {
        Self {
            executor_name: executor_name.clone(),
            executors: executors.clone(),
            next_index: 0,
        }
    }
}

impl<R> MessageHandler<R, SpawnActorMessage<R>> for RoundRobbinOrchestrator<R>
where
    R: AsyncRuntime,
{
    async fn handle(
        &mut self,
        message: SpawnActorMessage<R>,
        _: &ActorContext<R, Self::VirtualActor>,
    ) -> <SpawnActorMessage<R> as Message>::Result {
        let executor = &self.executors[self.next_index];
        let actor_task = executor.send(message).await??;
        self.next_index = if self.next_index == self.executors.len() - 1 {
            0
        } else {
            self.next_index + 1
        };
        Ok(actor_task)
    }
}
