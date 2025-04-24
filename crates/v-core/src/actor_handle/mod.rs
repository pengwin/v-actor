//! Actor handle module

mod inner;
mod join_handle;
mod weak;

use std::sync::Arc;
use std::time::Duration;

use crate::utils::ErrWithData;
use crate::virtual_actor::{ActorName, MessageSendError, VirtualActor};
use crate::{
    context::WeakContext,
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
    inner: Arc<Inner<R, A>>,
}

impl<R, A> ActorHandle<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    /// Creates a new actor handle from the mailbox sender.
    pub(crate) fn new(
        actor_name: ActorName,
        mailbox_tx: MailboxTx<R, A>,
        task: ActorTaskJoinHandle<R>,
        weak_ctx: WeakContext<R>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner::new(actor_name, mailbox_tx, weak_ctx, Some(task))),
        }
    }

    /// Creates a new actor handle from the mailbox sender.
    pub(crate) fn without_task(
        actor_name: ActorName,
        mailbox_tx: MailboxTx<R, A>,
        weak_ctx: WeakContext<R>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner::new(actor_name, mailbox_tx, weak_ctx, None)),
        }
    }

    /// Dispatches a message to the actor.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `ResponseReceiveError::ResponseReceiveError` - Underlying error from the response receiver channel.
    pub async fn dispatch<M: Message>(&self, msg: M) -> Result<(), ErrWithData<M, MessageSendError>>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        self.inner.dispatch(msg).await
    }

    /// Sends a message to the actor and waits for a response.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `MessageSendError::ResponsePromiseError` - Unable to receive response from the actor.
    pub async fn send<M: Message>(
        &self,
        msg: M,
    ) -> Result<M::Result, ErrWithData<M, MessageSendError>>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        self.inner.send(msg).await
    }

    /// Returns weak reference to this actor handle.
    #[must_use]
    pub fn downgrade(&self) -> WeakActorHandle<R, A> {
        let inner = Arc::downgrade(&self.inner);
        WeakActorHandle::new(inner)
    }

    /// Returns reference to weak execution context
    #[must_use]
    #[allow(clippy::missing_const_for_fn)]
    pub fn weak_ctx(&self) -> &WeakContext<R> {
        self.inner.weak_ctx()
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
    #[allow(clippy::missing_const_for_fn)]
    #[must_use]
    pub fn name(&self) -> ActorName {
        self.inner.name()
    }

    pub(crate) async fn wait_for_finish(&self) {
        self.inner.wait_for_finish().await;
    }

    pub(crate) async fn wait_shutdown(&self, timeout: Duration) -> bool {
        self.inner.wait_shutdown(timeout).await
    }

    pub(crate) async fn shutdown_gracefully(&self) {
        self.inner.shutdown_gracefully().await;
    }
}
