use std::{sync::Arc, time::Duration};

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{Actor, ActorWithId},
    actor_runner::{SpawnActorMessage, VirtualActorSpawner},
    context::{ActorContext, MessageContext},
    executor::{ExecutorHandle, ExecutorName},
    message::{Message, MessageHandler},
    utils::TasksLocalSet,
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

    #[tracing::instrument(skip(self))]
    async fn on_shutdown(&mut self) {
        let mut local_set = TasksLocalSet::<R>::new(Duration::from_secs(1));
        for executor in self.executors.iter() {
            if executor.name() == &self.executor_name {
                executor.shutdown_gracefully(false).await;
                continue;
            }
            let weak = executor.downgrade();
            let fut = async move {
                if let Some(executor) = weak.upgrade() {
                    executor.shutdown_gracefully(true).await;
                }
                true
            };
            local_set.add_fut(fut);
        }
        let result = local_set.wait().await;
        if result.timed_out != 0 {
            tracing::error!(
                "Unable to gracefully shutdown all executors. {}/{} tasks are timed out",
                result.timed_out,
                result.total
            );
        }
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
        message: MessageContext<R, SpawnActorMessage<R>>,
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
