use std::{
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use v_async_runtime::AsyncRuntime;
use v_verified_core::lifecycle::LifecycleFlags;

use crate::{
    DefaultRuntime,
    actor::{Actor, ActorParameters},
    address::{ActorAddress, LocalActorAddress},
    mailbox::{MailboxRx, MailboxSenderError},
    message::{FromMessage, HandleBy, Message},
    registry::ActorActivationError,
    runtime::RuntimeRef,
    virtual_actor::VirtualActor,
};

use super::super::MessageContext;
use super::inner::Inner;
use super::life_cycle_state::ActorLifecycleState;
use super::r#ref::ActorRef;

/// Creates
pub struct ActorContext<A: VirtualActor> {
    inner: Arc<Inner<A>>,
}

impl<A: VirtualActor> ActorContext<A> {
    /// Creates a new [`ActorContext`]
    pub(super) fn new<LA: Actor<VirtualActor = A>>(
        id: &A::Id,
        parameters: &ActorParameters,
        runtime_ref: &RuntimeRef,
    ) -> Self
    where
        A::Envelope: HandleBy<LA>,
    {
        Self {
            inner: Arc::new(Inner::new::<LA>(id, parameters, runtime_ref)),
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
        ActorRef::new(Arc::downgrade(&self.inner))
    }

    /// Notifies that the actor has started
    pub fn notify_started(&self) {
        self.inner.notify_started();
    }

    /// Notifies that the actor task has finished and the actor value was dropped.
    pub fn notify_finished(&self) {
        self.inner.notify_finished();
    }

    /// Runtime reference
    #[must_use]
    pub fn runtime_ref(&self) -> &RuntimeRef {
        &self.inner.runtime_ref
    }

    /// Waits for graceful cancellation
    pub async fn graceful_cancellation(&self) -> bool {
        self.inner.graceful_cancellation().await
    }

    /// Waits for context or runtime cancellation
    pub async fn cancellation(&self) {
        self.inner.cancellation().await;
    }

    /// The lifecycle flags set so far.
    pub(crate) fn lifecycle_flags(&self) -> LifecycleFlags {
        self.inner.lifecycle_flags()
    }

    /// Registers the mailbox receiver to be woken on the next lifecycle change.
    pub(crate) fn register_receiver(&self, waker: &std::task::Waker) {
        self.inner.register_receiver(waker);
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
            .sender
            .mailbox_tx()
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
        let tx = self.inner.sender.mailbox_tx().clone();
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
