use std::{sync::Arc, time::Duration};

use v_async_runtime::AsyncRuntime;

use crate::{
    local_address::LocalActorAddress,
    mailbox::{MailboxSenderError, MailboxTx},
    message::{FromMessage, Message},
    registry::ActorActivationError,
    virtual_actor::VirtualActor,
};

use super::Context;

/// Creates
pub struct ActorContext<R: AsyncRuntime, A: VirtualActor> {
    inner: Arc<Inner<R, A>>,
}

impl<R: AsyncRuntime, A: VirtualActor> ActorContext<R, A> {
    /// Creates a new `ActorContext`
    pub fn new(id: &A::Id, ctx: Context<R>, mailbox_tx: &MailboxTx<R, A>) -> Self {
        Self {
            inner: Arc::new(Inner {
                id: id.clone(),
                ctx,
                mailbox_tx: mailbox_tx.clone(),
            }),
        }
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

    /// Stops the actor, without waiting for pending messages
    pub fn stop(&self) {
        self.inner.ctx.stop();
    }

    pub(crate) fn increment_processed_count(&self) {
        self.inner.ctx.increment_processed_count();
    }

    /// Returns the actor id
    #[allow(clippy::missing_const_for_fn)]
    #[must_use]
    pub fn self_id(&self) -> &A::Id {
        &self.inner.id
    }

    /// Returns an actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub fn addr<A2>(&self, id: A2::Id) -> Result<LocalActorAddress<R, A2>, ActorActivationError>
    where
        A2: VirtualActor,
    {
        self.inner.ctx.addr::<A2>(id)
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
    pub async fn self_dispatch<M: Message>(&self, msg: M) -> Result<(), MailboxSenderError>
    where
        A::Envelope<R>: FromMessage<R, M>,
    {
        self.inner
            .mailbox_tx
            .send(msg, None, &self.inner.ctx.downgrade())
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
    pub fn schedule_dispatch<M: Message + 'static>(&self, msg: M, delay: Duration)
    where
        A::Envelope<R>: FromMessage<R, M>,
    {
        let tx = self.inner.mailbox_tx.clone();
        let weak_ctx = self.inner.ctx.downgrade();
        R::schedule_local_task(move || async move {
            R::sleep(delay).await;
            let res = tx.send(msg, None, &weak_ctx).await.map_err(|e| e.error);
            if let Err(e) = res {
                eprintln!("Failed to dispatch message: {e:?}");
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
