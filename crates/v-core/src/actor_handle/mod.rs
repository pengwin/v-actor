//! Actor handle module

mod inner;
mod join_handle;
mod weak;

use std::sync::Arc;
use std::time::Duration;

use crate::context::{MessageContext, WeakActorContext};
use crate::message::{FromMessage, Message};
use crate::utils::ErrWithData;
use crate::virtual_actor::{ActorName, MessageSendError, VirtualActor};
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
        id: A::Id,
        actor_name: ActorName,
        task: ActorTaskJoinHandle<R>,
        weak_ctx: WeakActorContext<R, A>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner::new(id, actor_name, weak_ctx, Some(task))),
        }
    }

    /// Creates a new actor handle from the mailbox sender.
    pub(crate) fn without_task(
        id: A::Id,
        actor_name: ActorName,
        weak_ctx: WeakActorContext<R, A>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner::new(id, actor_name, weak_ctx, None)),
        }
    }

    /// Sends an envelope to the actor.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    pub async fn send<E>(
        &self,
        envelope: E,
    ) -> Result<(), ErrWithData<A::Envelope<R>, MessageSendError>>
    where
        E: Into<A::Envelope<R>>,
    {
        self.inner.send(envelope).await
    }

    /// Dispatches a message to the actor.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `ResponseReceiveError::ResponseReceiveError` - Underlying error from the response receiver channel.
    #[tracing::instrument(
        skip(self, msg),
        fields(
            virtual_actor = ?A::name(),
            actor_id = ?self.id(),
            message = ?M::name(),
            actor = ?self.name(),
        )
    )]
    pub async fn dispatch_message<M: Message>(
        &self,
        msg: MessageContext<R, M>,
    ) -> Result<(), ErrWithData<MessageContext<R, M>, MessageSendError>>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        self.inner.dispatch_message(msg).await
    }

    /// Sends a message to the actor and waits for a response.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `MessageSendError::ResponsePromiseError` - Unable to receive response from the actor.
    #[tracing::instrument(
        skip(self, msg),
        fields(
            virtual_actor = ?A::name(),
            actor_id = ?self.id(),
            message = ?M::name(),
            actor = ?self.name(),
        )
    )]
    pub async fn send_message<M: Message>(
        &self,
        msg: MessageContext<R, M>,
    ) -> Result<M::Result, ErrWithData<MessageContext<R, M>, MessageSendError>>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        self.inner.send_message(msg).await
    }

    pub(crate) fn weak_ctx(&self) -> &WeakActorContext<R, A> {
        self.inner.weak_ctx()
    }

    /// Returns weak reference to this actor handle.
    #[must_use]
    pub fn downgrade(&self) -> WeakActorHandle<R, A> {
        let inner = Arc::downgrade(&self.inner);
        WeakActorHandle::new(inner)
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

    pub(crate) async fn wait_for_finish(&self) {
        self.inner.wait_for_finish().await;
    }

    pub(crate) async fn wait_shutdown(&self, timeout: Duration) -> bool {
        self.inner.wait_shutdown(timeout).await
    }

    pub(crate) async fn shutdown_gracefully(&self, with_wait: bool) {
        self.inner.shutdown_gracefully(with_wait).await;
    }
}
