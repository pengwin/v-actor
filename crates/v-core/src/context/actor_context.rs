use std::{
    sync::{Arc, Weak},
    time::Duration,
};

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::ActorParameters,
    address::{ActorAddress, LocalActorAddress},
    mailbox::{MailboxSenderError, MailboxTx},
    message::{FromMessage, Message},
    registry::ActorActivationError,
    virtual_actor::VirtualActor, DefaultRuntime,
};

use super::{Context, MessageContext};

/// A weak reference to an `ActorContext`
pub struct WeakActorContext<R: AsyncRuntime, A: VirtualActor> {
    inner: Weak<Inner<R, A>>,
}

impl<R: AsyncRuntime, A: VirtualActor> WeakActorContext<R, A> {
    /// Attempts to upgrade the `WeakActorContext` to a strong `ActorContext`.
    ///
    /// # Returns
    ///
    /// `Some(ActorContext)` if the upgrade is successful, or `None` if the
    /// inner value has been dropped.
    #[must_use]
    pub fn upgrade(&self) -> Option<ActorContext<R, A>> {
        self.inner.upgrade().map(|inner| ActorContext { inner })
    }
}

impl<R: AsyncRuntime, A: VirtualActor> Clone for WeakActorContext<R, A> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

/// Creates
pub struct ActorContext<R: AsyncRuntime, A: VirtualActor> {
    inner: Arc<Inner<R, A>>,
}

impl<R: AsyncRuntime, A: VirtualActor> ActorContext<R, A> {
    /// Creates a new [`ActorContext`]
    pub fn new(id: &A::Id, ctx: Context<R>, mailbox_tx: &MailboxTx<R, A>) -> Self {
        Self {
            inner: Arc::new(Inner {
                id: id.clone(),
                ctx,
                mailbox_tx: mailbox_tx.clone(),
            }),
        }
    }

    /// Downgrades the `ActorContext` to a `WeakActorContext`.
    #[must_use]
    pub fn downgrade(&self) -> WeakActorContext<R, A> {
        WeakActorContext {
            inner: Arc::downgrade(&self.inner),
        }
    }

    pub(crate) fn ctx(&self) -> &Context<R> {
        &self.inner.ctx
    }

    /// Return future to wait for context cancellation
    pub async fn cancellation(&self) {
        self.inner.ctx.cancellation().await;
    }

    /// Return future to wait for graceful cancellation
    pub async fn graceful_cancellation(&self) {
        self.inner.ctx.graceful_cancellation().await;
    }

    /// Gracefully shutdowns the actor
    pub fn graceful_shutdown(&self) {
        self.inner.ctx.graceful_shutdown();
    }

    /// stops the actor without waiting for the messages to be processed
    pub fn stop(&self) {
        self.inner.ctx.stop();
    }

    /// Waits for the actor to finish
    pub async fn wait_for_finish(&self) {
        self.inner.ctx.wait_for_finish().await;
    }

    /// Returns the actor parameters
    #[must_use]
    pub fn parameters(&self) -> &ActorParameters {
        self.inner.ctx.parameters()
    }

    pub(crate) fn mailbox(&self) -> &MailboxTx<R, A> {
        &self.inner.mailbox_tx
    }

    /// Returns the actor id
    #[must_use]
    pub fn self_id(&self) -> &A::Id {
        &self.inner.id
    }

    /// Returns a locally activated actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub fn local_addr<A2>(
        &self,
        id: &A2::Id,
    ) -> Result<LocalActorAddress<R, A2>, ActorActivationError>
    where
        A2: VirtualActor,
    {
        self.inner.ctx.local_addr::<A2>(id)
    }

    /// Returns a locally activated actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub async fn addr<A2>(&self, id: &A2::Id) -> Result<ActorAddress<R, A2>, ActorActivationError>
    where
        A2: VirtualActor,
    {
        self.inner.ctx.addr::<A2>(id).await
    }

    /// Dispatches a message to the current actor
    ///
    /// Arguments
    ///
    /// * `msg` - The message to be sent to the actor.
    /// * `responder` - used to return the result of the message back to the sender or `None` if sender will not wait for the result.
    ///
    /// # Errors
    ///
    /// * `MailboxSenderError` - Underlying error from the sender channel.
    pub async fn self_dispatch<M: Message>(
        &self,
        msg: MessageContext<R, M>,
    ) -> Result<(), MailboxSenderError>
    where
        A::Envelope<R>: FromMessage<R, M>,
    {
        self.inner
            .mailbox_tx
            .send((msg, None), &self.downgrade())
            .await
            .map_err(|e| e.error)
    }

    /// Dispatches a message to the current actor with a delay
    ///
    /// Arguments
    ///
    /// * `msg` - The message to be sent to the actor.
    /// * `responder` - used to return the result of the message back to the sender or `None` if sender will not wait for the result.
    ///
    /// # Errors
    ///
    /// * `MailboxSenderError` - Underlying error from the sender channel.
    pub fn schedule_dispatch<M: Message + 'static>(
        &self,
        msg: MessageContext<R, M>,
        delay: Duration,
    ) where
        A::Envelope<R>: FromMessage<R, M>,
    {
        let tx = self.inner.mailbox_tx.clone();
        let weak_ctx = self.downgrade();
        DefaultRuntime::schedule_local_task(move || async move {
            DefaultRuntime::sleep(delay).await;
            let res = tx.send((msg, None), &weak_ctx).await.map_err(|e| e.error);
            if let Err(e) = res {
                tracing::error!("Failed to dispatch message: {e:?}");
            }
        });
    }
}

impl<R: AsyncRuntime, A: VirtualActor> Clone for ActorContext<R, A> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

struct Inner<R: AsyncRuntime, A: VirtualActor> {
    id: A::Id,
    ctx: Context<R>,
    mailbox_tx: MailboxTx<R, A>,
}
