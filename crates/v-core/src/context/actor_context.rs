use std::{
    sync::{Arc, Weak},
    time::Duration,
};

use parking_lot::Mutex;
use v_async_runtime::AsyncRuntime;

use crate::{
    DefaultRuntime,
    actor::ActorParameters,
    address::{ActorAddress, LocalActorAddress},
    mailbox::{MailboxRx, MailboxSenderError, MailboxTx, new_mailbox},
    message::{FromMessage, Message},
    registry::ActorActivationError,
    runtime::RuntimeRef,
    virtual_actor::VirtualActor,
};

use super::context::ActorExecutionContext;

use super::MessageContext;

/// A weak reference to an `ActorContext`
pub struct WeakActorContext<A: VirtualActor> {
    inner: Weak<Inner<A>>,
}

impl<A: VirtualActor> WeakActorContext<A> {
    /// Attempts to upgrade the `WeakActorContext` to a strong `ActorContext`.
    ///
    /// # Returns
    ///
    /// `Some(ActorContext)` if the upgrade is successful, or `None` if the
    /// inner value has been dropped.
    #[must_use]
    pub fn upgrade(&self) -> Option<ActorContext<A>> {
        self.inner.upgrade().map(|inner| ActorContext { inner })
    }
}

impl<A: VirtualActor> Clone for WeakActorContext<A> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

/// Creates
pub struct ActorContext<A: VirtualActor> {
    inner: Arc<Inner<A>>,
}

impl<A: VirtualActor> ActorContext<A> {
    /// Creates a new [`ActorContext`]
    pub fn new(id: &A::Id, parameters: &ActorParameters, runtime_ref: &RuntimeRef) -> Self {
        let mbox_size = parameters.mailbox_size;
        let (mailbox_tx, mailbox_rx) = new_mailbox::<A>(mbox_size);
        let mailbox_rx = RxTakeContainer::new(mailbox_rx);
        let execution_ctx = ActorExecutionContext::new(parameters.clone(), runtime_ref);
        Self {
            inner: Arc::new(Inner {
                id: id.clone(),
                execution_ctx,
                mailbox_tx,
                mailbox_rx,
            }),
        }
    }

    /// Actor id
    #[must_use]
    pub fn id(&self) -> &A::Id {
        &self.inner.id
    }

    /// Downgrades the `ActorContext` to a `WeakActorContext`.
    #[must_use]
    pub fn downgrade(&self) -> WeakActorContext<A> {
        WeakActorContext {
            inner: Arc::downgrade(&self.inner),
        }
    }

    /// Notifies that the actor has finished processing
    pub fn notify_finish(&self) {
        self.inner.execution_ctx.notify_finish();
    }

    /// Return future to wait for context cancellation
    pub async fn cancellation(&self) {
        self.inner.execution_ctx.cancellation().await;
    }

    /// Runtime reference
    #[must_use]
    pub fn runtime_ref(&self) -> &RuntimeRef {
        self.inner.execution_ctx.runtime_ref()
    }

    /// Return future to wait for graceful cancellation
    pub async fn graceful_cancellation(&self) {
        self.inner.execution_ctx.graceful_cancellation().await;
    }

    /// Return true if graceful cancellation is requested
    #[must_use]
    pub fn is_gracefully_cancelled(&self) -> bool {
        self.inner.execution_ctx.is_gracefully_cancelled()
    }

    /// Takes the mailbox receiver, returning `None` if it has already been taken.
    /// This is typically called once when starting the actor's message processing loop.
    #[must_use]
    pub fn take_mailbox_rx(&self) -> Option<MailboxRx<A>> {
        self.inner.mailbox_rx.take()
    }

    /// Check if actor is finished
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.inner.execution_ctx.is_finished()
    }

    /// Increments the sent message count
    pub fn increment_sent_count(&self) {
        self.inner.execution_ctx.increment_sent_count();
    }

    /// Increments the processed message count
    pub fn increment_processed_count(&self) {
        self.inner.execution_ctx.increment_processed_count();
    }

    /// Returns the number of sent messages
    #[must_use]
    pub fn sent_count(&self) -> usize {
        self.inner.execution_ctx.sent_count()
    }

    /// Returns the number of processed messages
    #[must_use]
    pub fn processed_count(&self) -> usize {
        self.inner.execution_ctx.processed_count()
    }

    /// Gracefully shutdowns the actor
    pub fn graceful_shutdown(&self) {
        self.inner.execution_ctx.graceful_shutdown();
    }

    /// stops the actor without waiting for the messages to be processed
    pub fn stop(&self) {
        self.inner.execution_ctx.stop();
    }

    /// Waits for the actor to finish
    pub async fn wait_for_finish(&self) {
        self.inner.execution_ctx.wait_for_finish().await;
    }

    /// Returns the actor parameters
    #[must_use]
    pub fn parameters(&self) -> &ActorParameters {
        self.inner.execution_ctx.parameters()
    }

    pub(crate) fn mailbox(&self) -> &MailboxTx<A> {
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
    pub fn local_addr<A2>(&self, id: &A2::Id) -> Result<LocalActorAddress<A2>, ActorActivationError>
    where
        A2: VirtualActor,
    {
        self.inner.execution_ctx.local_addr::<A2>(id)
    }

    /// Returns a locally activated actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub async fn addr<A2>(&self, id: &A2::Id) -> Result<ActorAddress<A2>, ActorActivationError>
    where
        A2: VirtualActor,
    {
        self.inner.execution_ctx.addr::<A2>(id).await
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
        msg: MessageContext<M>,
    ) -> Result<(), MailboxSenderError>
    where
        A::Envelope: FromMessage<M>,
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
    pub fn schedule_dispatch<M: Message + 'static>(&self, msg: MessageContext<M>, delay: Duration)
    where
        A::Envelope: FromMessage<M>,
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

impl<A: VirtualActor> Clone for ActorContext<A> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

struct Inner<A: VirtualActor> {
    id: A::Id,
    execution_ctx: ActorExecutionContext,
    mailbox_tx: MailboxTx<A>,
    mailbox_rx: RxTakeContainer<A>,
}

/// Thread-safe container for taking the mailbox receiver
struct RxTakeContainer<A: VirtualActor> {
    mailbox_rx: Mutex<Option<MailboxRx<A>>>,
}

impl<A: VirtualActor> RxTakeContainer<A> {
    fn new(mailbox_rx: MailboxRx<A>) -> Self {
        Self {
            mailbox_rx: Mutex::new(Some(mailbox_rx)),
        }
    }

    fn take(&self) -> Option<MailboxRx<A>> {
        self.mailbox_rx.lock().take()
    }
}
