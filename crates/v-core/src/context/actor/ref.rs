use std::sync::Weak;
use std::sync::atomic::Ordering;

use futures_lite::FutureExt;

use crate::context::MessageContext;
use crate::mailbox::{ActorStoppedReasons, MailboxSenderError};
use crate::message::{FromMessage, Message};
use crate::runtime::RuntimeRef;
use crate::utils::{ErrWithData, Promise};
use crate::virtual_actor::{ActorName, MessageSendError};
use crate::{utils::Swappable, virtual_actor::VirtualActor};

use super::inner::Inner;
use super::life_cycle_state::ActorLifecycleState;
use super::stats::ActorStats;

type Envelope<A> = <A as VirtualActor>::Envelope;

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

impl<A: VirtualActor> Clone for ActorRef<A> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<A: VirtualActor> ActorRef<A> {
    pub(super) fn new(inner: Weak<Inner<A>>) -> Self {
        Self {
            inner: inner.into(),
        }
    }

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
        if let Some((ct, runtime_ct)) = self
            .inner
            .map(|ctx| (ctx.ct.clone(), ctx.runtime_ref.ct().clone()))
        {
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
