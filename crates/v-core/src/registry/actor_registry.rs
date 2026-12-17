use std::time::Duration;

use v_verified_core::lifecycle::InstancePhase;

use crate::{
    actor_task::ActorTaskHandle,
    context::ActorRef,
    utils::{Activated, Activation, SlotFailure, SlotHandle, SlotRegistry, TasksLocalSet},
    virtual_actor::VirtualActor,
};

use super::ActorActivationError;

impl<A: VirtualActor> SlotHandle for ActorTaskHandle<A> {
    type Ref = ActorRef<A>;

    fn to_ref(&self) -> Self::Ref {
        self.actor_ref().clone()
    }

    fn phase(&self) -> InstancePhase {
        Self::phase(self)
    }

    fn ref_phase(r: &Self::Ref) -> InstancePhase {
        r.lifecycle_state().phase()
    }

    fn stop(&self) {
        self.actor_ref().stop();
    }

    async fn released(&self) -> bool {
        self.actor_ref().wait_for_release().await
    }
}

/// One activation of an actor id, given to the activator to attach the created instance.
pub type ActorActivation<A> = Activation<<A as VirtualActor>::Id, ActorTaskHandle<A>>;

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
        F: FnOnce(A::Id, ActorActivation<A>) -> Fut + Send,
        Fut: Future<Output = Result<Activated<ActorTaskHandle<A>>, ActorActivationError>> + Send,
    {
        self.slots
            .get_or_init(id, activator, |failure| match failure {
                SlotFailure::ActivationCancelled => ActorActivationError::ExecutorStopped,
                SlotFailure::InstanceStillStopping => {
                    ActorActivationError::PreviousInstanceStillStopping(A::name())
                }
            })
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
