mod inner;
mod join_handle;
mod weak;

use std::sync::Arc;

use arc_swap::ArcSwapWeak;

use super::{VirtualActor, errors::MessageSendError};
use crate::{
    actor_runner::ActorRunnerError,
    context::ActorContext,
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
        ctx: ActorContext<R>,
    ) -> Self {
        Self {
            inner: Arc::new(Some(Inner::new(mailbox_tx, ctx, Some(task)))),
        }
    }

    /// Creates a new actor handle from the mailbox sender.
    pub(crate) fn without_task(mailbox_tx: MailboxTx<R, A>, ctx: ActorContext<R>) -> Self {
        Self {
            inner: Arc::new(Some(Inner::new(mailbox_tx, ctx, None))),
        }
    }

    /// Dispatches an envelope to the actor.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `ResponseReceiveError::ResponseReceiveError` - Underlying error from the response receiver channel.
    pub async fn dispatch_envelope(
        &self,
        envelope: Envelope<R, A>,
    ) -> Result<(), MessageSendError> {
        self.inner
            .as_ref() // ref to arc
            .as_ref() // ref to option
            .ok_or(MessageSendError::EmptyHandle)?
            .dispatch_envelope(envelope)
            .await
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
