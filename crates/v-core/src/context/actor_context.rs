use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use futures_lite::FutureExt;
use parking_lot::Mutex;
use v_async_runtime::AsyncRuntime;

use crate::{
    DefaultRuntime,
    actor::{Actor, ActorParameters},
    address::{ActorAddress, LocalActorAddress},
    mailbox::{ActorStoppedReasons, MailboxRx, MailboxSenderError, MailboxTx, new_mailbox},
    message::{FromMessage, HandleBy, Message},
    registry::ActorActivationError,
    runtime::RuntimeRef,
    utils::{
        CancellationHandle, CancellationToken, ErrWithData, NotifierHandle, Promise,
        Swappable,
    },
    virtual_actor::{ActorName, MessageSendError, VirtualActor},
};

use super::MessageContext;

type Envelope<A> = <A as VirtualActor>::Envelope;

/// Trait for creating an [`ActorContext`] for a given actor type
pub trait ActorWithContext<A: Actor> {
    /// Creates a new [`ActorContext`] for this actor type
    fn new_ctx(
        id: &<A::VirtualActor as VirtualActor>::Id,
        params: &ActorParameters,
        runtime: &RuntimeRef,
    ) -> ActorContext<A::VirtualActor> {
        ActorContext::<A::VirtualActor>::new::<A>(id, params, runtime)
    }
}

/// blanket impl for all actors
impl<T> ActorWithContext<T> for T where T: Actor {}

pub struct ActorStats {
    pub sent_messages: usize,
    pub processed_messages: usize,
}

/// Actor lifecycle states
#[derive(Debug, PartialEq, Eq)]
pub enum ActorLifecycleState {
    /// Actor is starting
    Starting,
    /// Actor has started
    Started,
    /// Actor stopped
    Stopped,
    /// Actor is finished
    Finished,
    /// Actor is gracefully stopped
    GracefullyStopped,
    /// Actor context is dropped or not initialized
    ContextDropped,
}

impl ActorLifecycleState {
    /// Returns true if the actor is in a terminal state ([`ActorLifecycleState::Finished`], [`ActorLifecycleState::ContextDropped`], [`ActorLifecycleState::Stopped`])
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Finished | Self::ContextDropped | Self::Stopped)
    }
}

/// A weak reference to an [`ActorContext`]
pub struct ActorRef<A: VirtualActor> {
    inner: Swappable<Inner<A>>,
}

impl<A: VirtualActor> Default for ActorRef<A> {
    fn default() -> Self {
        Self {
            inner: Swappable::default(),
        }
    }
}

impl<A: VirtualActor> ActorRef<A> {
    /// Returns id of the actor for which this ref was created.
    #[must_use]
    pub fn id(&self) -> Option<A::Id> {
        self.inner.map(|ctx| ctx.id.clone())
    }

    /// Local actor name if available
    #[must_use]
    pub fn local_actor_name(&self) -> Option<ActorName> {
        self.inner.map(|ctx| ctx.name.clone())
    }

    /// Actor stats
    #[must_use]
    pub fn stats(&self) -> Option<ActorStats> {
        self.inner.map(|ctx| ActorStats {
            sent_messages: ctx.sent_messages.load(Ordering::Acquire),
            processed_messages: ctx.processed_messages.load(Ordering::Acquire),
        })
    }

    /// Swap reference with a new one
    pub fn swap(&self, new_ref: Self) {
        self.inner.swap(new_ref.inner);
    }

    /// Increments the sent message count
    pub fn increment_sent_count(&self) {
        let _ = self
            .inner
            .map(|ctx| ctx.sent_messages.fetch_add(1, Ordering::Release));
    }

    /// Return future to wait for graceful cancellation
    pub async fn graceful_cancellation(&self) {
        if let Some(graceful_ct) = self.inner.map(|ctx| ctx.graceful_ct.clone()) {
            graceful_ct.wait().await;
        }
    }

    /// Return future to wait for context cancellation
    pub async fn cancellation(&self) {
        if let Some((ct, runtime_ct)) = self.inner.map(|ctx| (ctx.ct.clone(), ctx.runtime_ref.ct().clone())) {
            runtime_ct.wait().or(ct.wait()).await;
        }
    }

    /// Gracefully shutdowns the actor
    pub fn graceful_shutdown(&self) {
        let _ = self.inner.map(Inner::graceful_shutdown);
    }

    /// stops the actor without waiting for the messages to be processed
    pub fn stop(&self) {
        let _ = self.inner.map(Inner::stop);
    }

    /// Waits for the actor to finish
    pub async fn wait_for_finish(&self) {
        if let Some((ct, finish_notification)) = self
            .inner
            .map(|ctx| (ctx.ct.clone(), ctx.finish_notification.notifier()))
        {
            ct.wait().or(finish_notification.wait()).await;
        }
    }

    /// Returns true if the actor is in a terminal state
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        self.lifecycle_state().is_terminal()
    }

    /// Returns stage of the actor lifecycle
    #[must_use]
    pub fn lifecycle_state(&self) -> ActorLifecycleState {
        self.inner
            .map(Inner::lifecycle_state)
            .unwrap_or(ActorLifecycleState::ContextDropped)
    }

    /// Get runtime reference
    #[must_use]
    pub fn runtime_ref(&self) -> Option<RuntimeRef> {
        self.inner.map(|ctx| ctx.runtime_ref.clone())
    }

    /// Wait for the actor to start
    ///
    /// # Returns true if the actor has started, false if the actor context has been dropped
    pub async fn wait_for_start(&self) -> bool {
        if let Some(start_notification) = self.inner.map(|ctx| ctx.start_notification.notifier()) {
            start_notification.wait().await;
            true
        } else {
            false
        }
    }

    /// Sends an envelope to the actor.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `ResponseReceiveError::ResponseReceiveError` - Underlying error from the response receiver channel.
    pub async fn send<E>(
        &self,
        envelope: E,
    ) -> Result<(), ErrWithData<A::Envelope, MessageSendError>>
    where
        E: Into<A::Envelope>,
    {
        let Some(mailbox_tx) = self.inner.map(|ctx| ctx.mailbox_tx.clone()) else {
            let err = MessageSendError::MailboxSendError(MailboxSenderError::ActorStopped(
                ActorStoppedReasons::ActorContextDropped,
            ));
            return Err((Some(envelope.into()), err).into());
        };

        mailbox_tx
            .send(envelope, self)
            .await
            .map_err(ErrWithData::into_self)
    }

    /// Dispatches a message to the actor.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `ResponseReceiveError::ResponseReceiveError` - Underlying error from the response receiver channel.
    pub async fn dispatch_message<M: Message>(
        &self,
        msg: MessageContext<M>,
    ) -> Result<(), ErrWithData<MessageContext<M>, MessageSendError>>
    where
        Envelope<A>: FromMessage<M>,
    {
        self.send((msg, None))
            .await
            .map_err(MessageSendError::map_with_data::<A, M>)?;
        Ok(())
    }

    /*#[tracing::instrument(
        skip(self, msg),
        fields(
            virtual_actor = ?A::name(),
            actor_id = ?self.id(),
            message = ?M::name(),
            actor = ?self.name(),
        )
    )]*/
    /// Sends a message to the actor and waits for a response.
    ///
    /// # Errors
    ///
    /// * `MessageSendError::MailboxSenderError` - Underlying error from the sender channel.
    /// * `MessageSendError::ResponsePromiseError` - Unable to receive response from the actor.
    pub async fn send_message<M: Message>(
        &self,
        msg: MessageContext<M>,
    ) -> Result<M::Result, ErrWithData<MessageContext<M>, MessageSendError>>
    where
        Envelope<A>: FromMessage<M>,
    {
        let (tx, rx) = Promise::new();
        self.send((msg, Some(tx.into())))
            .await
            .map_err(MessageSendError::map_with_data::<A, M>)?;
        let response = rx
            .wait()
            .await
            .map_err(ErrWithData::from_err)?
            .map_err(ErrWithData::from_err)?;
        Ok(response)
    }
}

impl<A: VirtualActor> Clone for ActorRef<A> {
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
    fn new<LA: Actor<VirtualActor = A>>(
        id: &A::Id,
        parameters: &ActorParameters,
        runtime_ref: &RuntimeRef,
    ) -> Self
    where
        A::Envelope: HandleBy<LA>,
    {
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
                name: LA::name(),
                parameters: parameters.clone(),
                runtime_ref: runtime_ref.clone(),
                ch,
                ct,
                graceful_handle,
                graceful_ct,
                start_notification: NotifierHandle::default(),
                finish_notification: NotifierHandle::default(),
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

    /// Downgrades the [`ActorContext`] to a [`ActorRef`].
    #[must_use]
    pub fn downgrade(&self) -> ActorRef<A> {
        ActorRef {
            inner: Arc::downgrade(&self.inner).into(),
        }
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

    /// Return token to wait for graceful cancellation
    #[must_use]
    pub fn graceful_cancellation(&self) -> CancellationToken {
        self.inner.graceful_ct.clone()
    }

    /// Return token to wait for cancellation
    #[must_use]
    pub fn ct(&self) -> CancellationToken {
        self.inner.ct.clone()
    }

    /// Return token to wait for cancellation
    pub async fn cancellation(&self) {
        self.inner.cancellation().await;
    }

    /// Takes the mailbox receiver, returning `None` if it has already been taken.
    /// This is typically called once when starting the actor's message processing loop.
    #[must_use]
    pub fn take_mailbox_rx(&self) -> Option<MailboxRx<A>> {
        self.inner.mailbox_rx.take()
    }

    /// Increments the processed message count
    pub fn increment_processed_count(&self) {
        self.inner
            .processed_messages
            .fetch_add(1, Ordering::Release);
    }

    /// stops the actor without waiting for the messages to be processed
    pub fn stop(&self) {
        self.inner.stop();
    }

    /// Returns the actor parameters
    #[must_use]
    pub fn parameters(&self) -> &ActorParameters {
        &self.inner.parameters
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

    /// Gracefully shutdowns the actor
    pub fn graceful_shutdown(&self) {
        self.inner.graceful_shutdown();
    }

    /// Returns stage of the actor lifecycle
    #[must_use]
    pub fn lifecycle_state(&self) -> ActorLifecycleState {
        self.inner.lifecycle_state()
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
    name: ActorName,
    parameters: ActorParameters,
    runtime_ref: RuntimeRef,
    ch: CancellationHandle,
    ct: CancellationToken,
    graceful_handle: CancellationHandle,
    graceful_ct: CancellationToken,
    start_notification: NotifierHandle,
    finish_notification: NotifierHandle,
    sent_messages: AtomicUsize,
    processed_messages: AtomicUsize,
    mailbox_tx: MailboxTx<A>,
    mailbox_rx: RxTakeContainer<A>,
}

impl<A: VirtualActor> Inner<A> {
    /// Returns stage of the actor lifecycle
    pub fn lifecycle_state(&self) -> ActorLifecycleState {
        if self.finish_notification.is_notified() {
            return ActorLifecycleState::Finished;
        }
        if self.ct.is_cancelled() {
            return ActorLifecycleState::Stopped;
        }
        if self.graceful_ct.is_cancelled() {
            return ActorLifecycleState::GracefullyStopped;
        }
        if self.start_notification.is_notified() {
            return ActorLifecycleState::Started;
        }
        ActorLifecycleState::Starting
    }

    /// Gracefully shutdowns the actor
    pub fn graceful_shutdown(&self) {
        self.graceful_handle.cancel();
    }

    /// Stop the actor without waiting for the messages to be processed
    pub fn stop(&self) {
        self.ch.cancel();
    }

    /// Return future to wait for context cancellation
    async fn cancellation(&self) {
        self.runtime_ref.ct().wait().or(self.ct.wait()).await;
    }
}

impl<A: VirtualActor> Drop for Inner<A> {
    fn drop(&mut self) {
        self.finish_notification.notify();
        self.graceful_handle.cancel();
        self.ch.cancel();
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
