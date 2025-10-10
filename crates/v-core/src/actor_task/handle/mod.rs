//! Actor handle module

mod join_handle;

use std::time::Duration;

use crate::context::ActorRef;
use crate::virtual_actor::{ActorName, VirtualActor};

/// Export [`ActorTaskJoinHandle`]
pub use join_handle::ActorTaskJoinHandle;

/// Reference to an actor.
pub struct ActorTaskHandle<A>
where
    A: VirtualActor,
{
    id: A::Id,
    // Underlying local actor name for which handle was created
    actor_name: ActorName,
    actor_ref: ActorRef<A>,
    task: Option<ActorTaskJoinHandle>,
}

impl<A> ActorTaskHandle<A>
where
    A: VirtualActor,
{
    /// Creates a new actor handle from the mailbox sender.
    pub(crate) fn new(
        id: A::Id,
        actor_name: ActorName,
        task: ActorTaskJoinHandle,
        actor_ref: ActorRef<A>,
    ) -> Self {
        Self {
            id,
            actor_name,
            actor_ref,
            task: Some(task),
        }
    }

    /// Creates a new actor handle from the mailbox sender.
    pub(crate) fn without_task(id: A::Id, actor_name: ActorName, actor_ref: ActorRef<A>) -> Self {
        Self {
            id,
            actor_name,
            actor_ref,
            task: None,
        }
    }

    pub(crate) fn actor_ref(&self) -> &ActorRef<A> {
        &self.actor_ref
    }

    /// Returns true if the actor task is finished
    #[must_use]
    pub fn is_finished(&self) -> bool {
        if self.actor_ref.is_finished() {
            return true;
        }

        self.is_finished()
    }

    /// Returns true if the actor task is gracefully stopped
    #[must_use]
    pub fn is_graceful_stopped(&self) -> bool {
        self.actor_ref.is_gracefully_cancelled()
    }

    /// Returns actor name for which this handle was created
    #[must_use]
    pub fn name(&self) -> &ActorName {
        &self.actor_name
    }

    /// Returns actor id
    #[must_use]
    pub fn id(&self) -> &A::Id {
        &self.id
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

    /// Returns true if the executor has finished.
    #[must_use]
    pub fn is_task_finished(&self) -> bool {
        self.task
            .as_ref()
            .is_some_and(ActorTaskJoinHandle::is_finished)
    }
}

impl<A> Drop for ActorTaskHandle<A>
where
    A: VirtualActor,
{
    fn drop(&mut self) {
        self.actor_ref.stop();
    }
}
