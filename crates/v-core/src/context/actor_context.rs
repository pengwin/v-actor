use std::{
    sync::{
        Arc, Weak,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use futures_lite::FutureExt;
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
    utils::{CancellationHandle, CancellationToken, Notifier},
    virtual_actor::VirtualActor,
};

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

    /// Wait for the actor to start
    ///
    /// # Returns true if the actor has started, false if the actor context has been dropped
    pub async fn wait_for_start(&self) -> bool {
        if let Some(ctx) = self.upgrade() {
            ctx.inner.start_notification.wait().await;
            true
        } else {
            false
        }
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
        let ch = CancellationHandle::default();
        let graceful_handle = CancellationHandle::default();
        let ct = ch.cancellation_token();
        let graceful_ct = graceful_handle.cancellation_token();
        Self {
            inner: Arc::new(Inner {
                id: id.clone(),
                parameters: parameters.clone(),
                runtime_ref: runtime_ref.clone(),
                ch,
                ct,
                graceful_handle,
                graceful_ct,
                start_notification: Notifier::default(),
                finish_notification: Notifier::default(),
                sent_messages: AtomicUsize::new(0),
                processed_messages: AtomicUsize::new(0),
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

    /// Return future to wait for context cancellation
    pub async fn cancellation(&self) {
        self.inner
            .runtime_ref
            .ct()
            .wait()
            .or(self.inner.ct.wait())
            .await;
    }

    /// Notifies that the actor has started
    pub fn notify_started(&self) {
        self.inner.start_notification.notify();
    }

    /// Runtime reference
    #[must_use]
    pub fn runtime_ref(&self) -> &RuntimeRef {
        &self.inner.runtime_ref
    }

    /// Return future to wait for graceful cancellation
    pub async fn graceful_cancellation(&self) {
        self.inner.graceful_ct.wait().await;
    }

    /// Return true if graceful cancellation is requested
    #[must_use]
    pub fn is_gracefully_cancelled(&self) -> bool {
        self.inner.graceful_ct.is_cancelled()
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
        self.inner.finish_notification.is_notified()
    }

    /// Increments the sent message count
    pub fn increment_sent_count(&self) {
        self.inner.sent_messages.fetch_add(1, Ordering::Release);
    }

    /// Increments the processed message count
    pub fn increment_processed_count(&self) {
        self.inner
            .processed_messages
            .fetch_add(1, Ordering::Release);
    }

    /// Returns the number of sent messages
    #[must_use]
    pub fn sent_count(&self) -> usize {
        self.inner.sent_messages.load(Ordering::Acquire)
    }

    /// Returns the number of processed messages
    #[must_use]
    pub fn processed_count(&self) -> usize {
        self.inner.processed_messages.load(Ordering::Acquire)
    }

    /// Gracefully shutdowns the actor
    pub fn graceful_shutdown(&self) {
        self.inner.graceful_handle.cancel();
    }

    /// stops the actor without waiting for the messages to be processed
    pub fn stop(&self) {
        self.inner.ch.cancel();
    }

    /// Waits for the actor to finish
    pub async fn wait_for_finish(&self) {
        self.inner.finish_notification.wait().await;
    }

    /// Returns the actor parameters
    #[must_use]
    pub fn parameters(&self) -> &ActorParameters {
        &self.inner.parameters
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
        self.runtime_ref().local_addr::<A2>(id)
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
        self.runtime_ref().addr::<A2>(id).await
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
    parameters: ActorParameters,
    runtime_ref: RuntimeRef,
    ch: CancellationHandle,
    ct: CancellationToken,
    graceful_handle: CancellationHandle,
    graceful_ct: CancellationToken,
    start_notification: Notifier,
    finish_notification: Notifier,
    sent_messages: AtomicUsize,
    processed_messages: AtomicUsize,
    mailbox_tx: MailboxTx<A>,
    mailbox_rx: RxTakeContainer<A>,
}

impl<A: VirtualActor> Drop for Inner<A> {
    fn drop(&mut self) {
        self.finish_notification.notify();
        self.graceful_handle.cancel();
    }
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
