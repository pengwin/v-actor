use parking_lot::Mutex;
use v_verified_core::lifecycle::InstancePhase;

use super::ActorTaskJoinHandle;
use crate::actor_task::ActorRunnerError;
use crate::context::ActorRef;
use crate::virtual_actor::{ActorName, VirtualActor};
use std::time::Duration;

/// Reference to an actor.
pub struct ActorTaskHandle<A>
where
    A: VirtualActor,
{
    id: A::Id,
    // Underlying local actor name for which handle was created
    actor_name: ActorName,
    actor_ref: ActorRef<A>,
    /// Join handle of the actor task. The handle exists from the moment the actor context is
    /// created, so the task is set later, once the executor has spawned it.
    task: Mutex<Option<ActorTaskJoinHandle>>,
}

impl<A> ActorTaskHandle<A>
where
    A: VirtualActor,
{
    /// Creates a new actor handle from the mailbox sender.
    pub fn new(
        id: A::Id,
        actor_name: ActorName,
        task: ActorTaskJoinHandle,
        actor_ref: ActorRef<A>,
    ) -> Self {
        Self {
            id,
            actor_name,
            actor_ref,
            task: Mutex::new(Some(task)),
        }
    }

    /// Creates a new actor handle from the mailbox sender.
    pub(crate) fn without_task(id: A::Id, actor_name: ActorName, actor_ref: ActorRef<A>) -> Self {
        Self {
            id,
            actor_name,
            actor_ref,
            task: Mutex::new(None),
        }
    }

    /// The reference to the instance this handle runs.
    pub fn actor_ref(&self) -> &ActorRef<A> {
        &self.actor_ref
    }

    /// Stores the join handle of the spawned actor task.
    pub(crate) fn set_task(&self, task: ActorTaskJoinHandle) {
        *self.task.lock() = Some(task);
    }

    /// Joins the actor task. Returns `None` when there is no task to join.
    pub(crate) async fn join_task(&self) -> Option<Result<(), ActorRunnerError>> {
        let mut task = self.task.lock().take()?;
        task.join().await
    }

    /// Returns true if the actor no longer accepts messages
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        if self.actor_ref.is_terminal() {
            return true;
        }

        self.is_task_finished()
    }

    /// Phase of the actor instance. It is released once its task has finished or its
    /// context was dropped; a stop that was only requested leaves it stopping.
    #[must_use]
    pub fn phase(&self) -> InstancePhase {
        if self.is_task_finished() {
            return InstancePhase::Released;
        }
        self.actor_ref.lifecycle_state().phase()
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
        if self.task.lock().is_none() {
            return self.actor_ref.wait_for_release().await;
        }
        let poll_interval = Duration::from_millis(1);
        crate::utils::poll_until_finished(poll_interval, timeout, || self.is_task_finished()).await
    }

    pub(crate) async fn shutdown_gracefully(&self, with_wait: bool) {
        self.actor_ref.graceful_shutdown();
        if with_wait {
            self.actor_ref.wait_for_finish().await;
        }
    }

    /// Returns true if the actor task has finished.
    #[must_use]
    pub fn is_task_finished(&self) -> bool {
        self.task
            .lock()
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
