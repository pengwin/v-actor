use std::time::Duration;

use crate::{
    actor_task::ActorTaskHandle,
    context::ActorRef,
    utils::{SlotHandle, SlotRegistry, TasksLocalSet},
    virtual_actor::VirtualActor,
};

use super::ActorActivationError;

impl<A: VirtualActor> SlotHandle for ActorTaskHandle<A> {
    type Ref = ActorRef<A>;

    fn to_ref(&self) -> Self::Ref {
        self.actor_ref().clone()
    }

    fn is_terminal(&self) -> bool {
        Self::is_terminal(self)
    }

    fn is_ref_terminal(r: &Self::Ref) -> bool {
        r.is_terminal()
    }
}

pub struct ActorRegistry<A>
where
    A: VirtualActor,
{
    slots: SlotRegistry<A::Id, ActorTaskHandle<A>>,
}

impl<A> ActorRegistry<A>
where
    A: VirtualActor,
{
    pub fn new() -> Self {
        Self {
            slots: SlotRegistry::new(),
        }
    }

    pub async fn get_or_init<F, Fut>(
        &self,
        id: &A::Id,
        activator: F,
    ) -> Result<ActorRef<A>, ActorActivationError>
    where
        F: FnOnce(A::Id) -> Fut + Send,
        Fut: Future<Output = Result<ActorTaskHandle<A>, ActorActivationError>> + Send,
    {
        self.slots
            .get_or_init(id, activator, || ActorActivationError::ExecutorStopped)
            .await
    }

    pub fn remove_if_stopped(&self, id: &A::Id) -> Option<ActorTaskHandle<A>> {
        self.slots.remove_if_stopped(id)
    }

    pub fn shutdown_gracefully(&self, waiters: &mut TasksLocalSet) {
        for handle in self.slots.snapshot_active() {
            waiters.add_fut(async move {
                handle.shutdown_gracefully(true).await;
                true
            });
        }
    }

    pub fn wait_shutdown(&self, waiters: &mut TasksLocalSet, timeout: Duration) {
        for handle in self.slots.snapshot_active() {
            waiters.add_fut(async move { handle.wait_shutdown(timeout).await });
        }
    }
}
