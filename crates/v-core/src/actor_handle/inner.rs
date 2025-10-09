use std::time::Duration;

use crate::{
    context::ActorRef,
    virtual_actor::{ActorName, VirtualActor},
};

use super::ActorTaskJoinHandle;

pub struct Inner<A>
where
    A: VirtualActor,
{
    pub id: A::Id,
    // Underlying local actor name for which handle was created
    pub actor_name: ActorName,
    actor_ref: ActorRef<A>,
    task: Option<ActorTaskJoinHandle>,
}

impl<A> Inner<A>
where
    A: VirtualActor,
{
    /// Creates a new actor handle from the mailbox sender.
    pub const fn new(
        id: A::Id,
        actor_name: ActorName,
        ctx: ActorRef<A>,
        task: Option<ActorTaskJoinHandle>,
    ) -> Self {
        Self {
            id,
            actor_name,
            actor_ref: ctx,
            task,
        }
    }

    pub fn is_graceful_stopped(&self) -> bool {
        self.actor_ref.is_gracefully_cancelled()
    }

    pub fn is_finished(&self) -> bool {
        if self.actor_ref.is_finished() {
            return true;
        }

        self.task
            .as_ref()
            .is_some_and(ActorTaskJoinHandle::is_finished)
    }

    pub fn actor_ref(&self) -> &ActorRef<A> {
        &self.actor_ref
    }

    pub(crate) async fn wait_shutdown(&self, timeout: Duration) -> bool {
        let Some(task) = &self.task else {
            return true;
        };
        let poll_interval = Duration::from_millis(1);
        task.wait_for_finish(poll_interval, timeout).await
    }

    pub(crate) async fn shutdown_gracefully(&self, with_wait: bool) {
        self.actor_ref.graceful_shutdown();
        if with_wait {
            self.actor_ref.wait_for_finish().await;
        }
    }
}

impl<A> Drop for Inner<A>
where
    A: VirtualActor,
{
    fn drop(&mut self) {
        self.actor_ref.stop();
    }
}
