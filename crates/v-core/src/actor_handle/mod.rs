//! Actor handle module

mod inner;
mod join_handle;
mod weak;

use std::sync::Arc;

use arc_swap::ArcSwapWeak;

use crate::virtual_actor::{ActorName, MessageSendError, VirtualActor};
use crate::{
    actor_runner::ActorRunnerError,
    context::WeakActorContext,
    mailbox::MailboxTx,
    message::{FromMessage, Message},
};
use v_async_runtime::AsyncRuntime;

use inner::Inner;

pub use join_handle::ActorTaskJoinHandle;
pub use weak::WeakActorHandle;

type Envelope<R, A> = <A as VirtualActor>::Envelope<R>;

/// Reference to an actor.
pub struct ActorHandle<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    inner: Arc<Option<Inner<R, A>>>,
}

impl<R, A> ActorHandle<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    /// Creates a new actor handle from the mailbox sender.
    pub(crate) fn new(
        mailbox_tx: MailboxTx<R, A>,
        task: ActorTaskJoinHandle<R>,
        weak_ctx: WeakActorContext<R>,
    ) -> Self {
        Self {
            inner: Arc::new(Some(Inner::new(mailbox_tx, weak_ctx, Some(task)))),
        }
    }

    /// Creates a new actor handle from the mailbox sender.
    pub(crate) fn without_task(mailbox_tx: MailboxTx<R, A>, weak_ctx: WeakActorContext<R>) -> Self {
        Self {
            inner: Arc::new(Some(Inner::new(mailbox_tx, weak_ctx, None))),
        }
    }

    /// Dispatches a message to the actor.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `ResponseReceiveError::ResponseReceiveError` - Underlying error from the response receiver channel.
    pub async fn dispatch<M: Message>(&self, msg: M) -> Result<(), MessageSendError>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        self.inner
            .as_ref() // ref to arc
            .as_ref() // ref to option
            .ok_or(MessageSendError::EmptyHandle)?
            .dispatch(msg)
            .await
    }

    /// Sends a message to the actor and waits for a response.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `MessageSendError::ResponsePromiseError` - Unable to receive response from the actor.
    pub async fn send<M: Message>(&self, msg: M) -> Result<M::Result, MessageSendError>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        self.inner
            .as_ref() // ref to arc
            .as_ref() // ref to option
            .ok_or(MessageSendError::EmptyHandle)?
            .send(msg)
            .await
    }

    /// Returns weak reference to this actor handle.
    #[must_use]
    pub fn downgrade(&self) -> WeakActorHandle<R, A> {
        let inner = ArcSwapWeak::new(Arc::downgrade(&self.inner));
        WeakActorHandle::new(inner)
    }

    /// Returns reference to weak actor context
    #[must_use]
    pub fn weak_ctx(&self) -> Option<&WeakActorContext<R>> {
        self.inner
            .as_ref() // ref to arc
            .as_ref() // ref to option
            .map(inner::Inner::weak_ctx)
    }

    /// Returns true if the actor task is finished
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.inner
            .as_ref() // ref to arc
            .as_ref() // ref to option
            .is_some_and(Inner::is_finished)
    }

    /// Returns true if the actor task is gracefully stopped
    pub fn is_graceful_stopped(&self) -> bool {
        self.inner
            .as_ref() // ref to arc
            .as_ref()
            .is_some_and(Inner::is_graceful_stopped)
    }

    /// Returns actor name for which this handle was created
    #[must_use]
    pub fn name(&self) -> Option<ActorName> {
        if let Some(inner) = self.inner.as_ref() {
            return inner.weak_ctx().name();
        }
        None
    }

    /// Joins actor task and return result
    #[must_use]
    pub async fn join_task(self) -> Option<Result<(), ActorRunnerError>> {
        let mut inner = Arc::into_inner(self.inner)?;
        let mut task = inner.take()?.take_task()?;
        task.join().await
    }

    pub(crate) async fn wait_for_finish(&self) {
        let inner = self
            .inner
            .as_ref() // ref to arc
            .as_ref(); // ref to option

        if let Some(inner) = inner {
            inner.wait_for_finish().await;
        } else {
            // Actor is already finished
        }
    }
}
