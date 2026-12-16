use std::{sync::Arc, time::Duration};

use crate::{
    actor::{Actor, ActorWithId},
    actor_task::{SpawnActorMessage, VirtualActorSpawner},
    context::{ActorContext, MessageContext},
    executor::{ExecutorHandle, ExecutorName},
    message::{Message, MessageHandler},
    utils::TasksLocalSet,
    virtual_actor::{ActorName, name_literal},
};

use v_round_robin::RoundRobin;

pub struct RoundRobbinOrchestrator {
    executor_name: ExecutorName,
    executors: Arc<[ExecutorHandle]>,
    scheduler: Option<RoundRobin>,
}

impl Actor for RoundRobbinOrchestrator {
    type VirtualActor = VirtualActorSpawner;

    fn name() -> ActorName {
        static ACTOR_NAME: ActorName = name_literal!(stringify!(RoundRobbinOrchestrator));
        ACTOR_NAME.clone()
    }

    #[tracing::instrument(skip(self))]
    async fn on_shutdown(&mut self) {
        let mut local_set = TasksLocalSet::new(Duration::from_secs(1));
        for executor in self.executors.iter() {
            if executor.name() == &self.executor_name {
                executor.shutdown_gracefully(false).await;
                continue;
            }

            let spawner_ref = executor.weak();
            let fut = async move {
                spawner_ref.graceful_shutdown();
                spawner_ref.wait_for_finish().await;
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

impl ActorWithId<ExecutorName> for RoundRobbinOrchestrator {
    fn id(&self) -> &ExecutorName {
        &self.executor_name
    }
}

impl RoundRobbinOrchestrator {
    pub(super) fn new(executor_name: &ExecutorName, executors: &Arc<[ExecutorHandle]>) -> Self {
        Self {
            executor_name: executor_name.clone(),
            executors: executors.clone(),
            scheduler: RoundRobin::new(executors.len()),
        }
    }
}

impl MessageHandler<SpawnActorMessage> for RoundRobbinOrchestrator {
    async fn handle(
        &mut self,
        message: MessageContext<SpawnActorMessage>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> <SpawnActorMessage as Message>::Result {
        let Some(idx) = self.scheduler.as_mut().and_then(RoundRobin::next_slot) else {
            return Err(crate::executor::ActorSpawnError::RuntimeIsDropped);
        };
        let Some(executor) = self.executors.get(idx) else {
            return Err(crate::executor::ActorSpawnError::RuntimeIsDropped);
        };
        let executor_ref = executor.weak();
        let actor_task = executor_ref.send(message).await??;
        Ok(actor_task)
    }
}
