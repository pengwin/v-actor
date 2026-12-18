use std::sync::Weak;
use std::sync::atomic::Ordering;

use futures_lite::FutureExt;
use v_async_runtime::AsyncRuntime;

use v_verified_core::lifecycle::{SendDecision, check_send};

use crate::DefaultRuntime;

use crate::context::MessageContext;
use crate::mailbox::{ActorStoppedReasons, MailboxSenderError};
use crate::message::{FromMessage, Message};
use crate::runtime::RuntimeRef;
use crate::utils::{ErrWithData, Promise};
use crate::virtual_actor::{ActorName, MessageSendError};
use crate::{utils::Swappable, virtual_actor::VirtualActor};

use super::inner::Inner;
use super::life_cycle_state::ActorLifecycleState;
use super::sender::ActorSender;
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
    /// Creates a reference from a weak pointer to the actor context state.
    #[must_use]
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
    #[must_use]
    pub async fn graceful_cancellation(&self) -> bool {
        if let Some(lifecycle) = self.inner.map(|ctx| ctx.lifecycle.clone()) {
            lifecycle.wait_graceful_stopped().await
        } else {
            false
        }
    }

    /// Return future to wait for context cancellation. A cancelled runtime stops the actor,
    /// so this wait ends with it too.
    pub async fn cancellation(&self) -> bool {
        if let Some(lifecycle) = self.inner.map(|ctx| ctx.lifecycle.clone()) {
            lifecycle.wait_stopped().await
        } else {
            false
        }
    }

    /// Waits until the mailbox closes for senders: a stop, a graceful shutdown, the drop of
    /// the context or a cancelled runtime. Completes at once when the context is gone.
    pub async fn closed(&self) {
        if let Some(lifecycle) = self.inner.map(|ctx| ctx.lifecycle.clone()) {
            let _ = lifecycle.wait_closed().await;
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

    /// Waits until the actor instance no longer exists: its task finished or its context
    /// was dropped. A stop that was only requested does not end the wait.
    pub async fn wait_for_finish(&self) {
        if let Some(lifecycle) = self.inner.map(|ctx| ctx.lifecycle.clone()) {
            lifecycle.wait_released().await;
        }
    }

    /// Waits for the actor instance to be released, for at most the runtime's actor shutdown
    /// timeout. Returns `false` when the instance still exists after that.
    pub async fn wait_for_release(&self) -> bool {
        let Some(timeout) = self.runtime_ref().map(|r| r.actor_shutdown_timeout()) else {
            return true;
        };
        let released = async {
            self.wait_for_finish().await;
            true
        };
        let timed_out = async {
            DefaultRuntime::sleep(timeout).await;
            self.lifecycle_state().is_released()
        };
        released.or(timed_out).await
    }

    /// Returns true if the actor is in a terminal state
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        self.lifecycle_state().is_terminal()
    }

    /// What a sender needs to put messages into the mailbox, if the actor context still exists.
    #[must_use]
    pub fn sender(&self) -> Option<ActorSender<A>> {
        self.inner.map(Inner::sender)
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
        if let Some(lifecycle) = self.inner.map(|ctx| ctx.lifecycle.clone()) {
            lifecycle.wait_started().await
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
        let envelope = envelope.into();
        let Some(inner) = self.inner.upgrade() else {
            let err = MessageSendError::MailboxSendError(MailboxSenderError::ActorStopped(
                ActorStoppedReasons::ActorContextDropped,
            ));
            return Err((Some(envelope), err).into());
        };
        // The common case with one look at the context: a running actor whose mailbox has
        // room. Everything else takes the path below, which waits and reports why it failed.
        let envelope = if check_send(inner.lifecycle_state()) == SendDecision::Allow {
            match inner.mailbox_tx.try_send(envelope) {
                Ok(()) => {
                    inner.sent_messages.fetch_add(1, Ordering::Release);
                    return Ok(());
                }
                Err(envelope) => envelope,
            }
        } else {
            envelope
        };
        let mailbox_tx = inner.mailbox_tx.clone();
        // Not held while waiting: the reference stays weak.
        drop(inner);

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
