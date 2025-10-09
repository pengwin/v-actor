//! Actor handle module

mod inner;
mod join_handle;

use std::sync::Arc;
use std::time::Duration;

use crate::context::ActorRef;
use crate::virtual_actor::{ActorName, VirtualActor};

use inner::Inner;

pub use join_handle::ActorTaskJoinHandle;

/// Reference to an actor.
pub struct ActorHandle<A>
where
    A: VirtualActor,
{
    inner: Arc<Inner<A>>,
}

impl<A> ActorHandle<A>
where
    A: VirtualActor,
{
    /// Creates a new actor handle from the mailbox sender.
    pub(crate) fn new(
        id: A::Id,
        actor_name: ActorName,
        task: ActorTaskJoinHandle,
        weak_ctx: ActorRef<A>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner::new(id, actor_name, weak_ctx, Some(task))),
        }
    }

    /// Creates a new actor handle from the mailbox sender.
    pub(crate) fn without_task(id: A::Id, actor_name: ActorName, weak_ctx: ActorRef<A>) -> Self {
        Self {
            inner: Arc::new(Inner::new(id, actor_name, weak_ctx, None)),
        }
    }

    pub(crate) fn actor_ref(&self) -> &ActorRef<A> {
        self.inner.actor_ref()
    }

    /// Returns true if the actor task is finished
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.inner.is_finished()
    }

    /// Returns true if the actor task is gracefully stopped
    #[must_use]
    pub fn is_graceful_stopped(&self) -> bool {
        self.inner.is_graceful_stopped()
    }

    /// Returns actor name for which this handle was created
    #[must_use]
    pub fn name(&self) -> &ActorName {
        &self.inner.actor_name
    }

    /// Returns actor id
    #[must_use]
    pub fn id(&self) -> &A::Id {
        &self.inner.id
    }

    pub(crate) async fn wait_shutdown(&self, timeout: Duration) -> bool {
        self.inner.wait_shutdown(timeout).await
    }

    pub(crate) async fn shutdown_gracefully(&self, with_wait: bool) {
        self.inner.shutdown_gracefully(with_wait).await;
    }
}
