use v_async_runtime::{MpscSender, MpscSenderError, RuntimeMpscSender};
use v_verified_core::lifecycle::{ActorLifecycleState, SendDecision, check_send};

use crate::DefaultRuntime;
use crate::context::{ActorRef, MessageContext};
use crate::message::{FromMessage, Message, Responder};
use crate::utils::ErrWithData;
use crate::virtual_actor::VirtualActor;

use super::errors::MailboxSenderError;

/// Sender for the mailbox.
pub struct MailboxTx<A>
where
    A: VirtualActor,
{
    sender: RuntimeMpscSender<DefaultRuntime, A::Envelope>,
}

impl<A> Clone for MailboxTx<A>
where
    A: VirtualActor,
{
    fn clone(&self) -> Self {
        Self {
            sender: self.sender.clone(),
        }
    }
}

impl<A> MailboxTx<A>
where
    A: VirtualActor,
{
    /// Creates a new mailbox sender from sender channel.
    #[must_use]
    pub const fn new(sender: RuntimeMpscSender<DefaultRuntime, A::Envelope>) -> Self {
        Self { sender }
    }

    /// Sends an envelope to the mailbox.
    ///
    /// Arguments
    ///
    /// * `envelope` - The envelope to be sent to the actor.
    ///
    /// # Errors
    ///
    /// * `MailboxSenderError` - Underlying error from the sender channel.
    pub async fn send<E>(
        &self,
        envelope: E,
        actor_ref: &ActorRef<A>,
    ) -> Result<(), ErrWithData<A::Envelope, MailboxSenderError>>
    where
        E: Into<A::Envelope>,
    {
        let envelope = envelope.into();
        let lifecycle_state = actor_ref.lifecycle_state();

        match check_send(lifecycle_state) {
            SendDecision::Allow => {}
            SendDecision::RejectCancelled => {
                return Err((None, MailboxSenderError::SendingCancelled).into());
            }
            SendDecision::RejectStopped(reason) => {
                let err = MailboxSenderError::ActorStopped(reason.into());
                return Err((Some(envelope), err).into());
            }
        }

        // The state was checked above, so a mailbox with room takes the envelope at once:
        // a stop arriving now is the same race as one arriving just after the send.
        let envelope = match self.sender.try_send(envelope) {
            Ok(()) => {
                actor_ref.increment_sent_count();
                return Ok(());
            }
            Err(envelope) => envelope,
        };

        // A full or closed mailbox: wait for room, unless the mailbox closes first. One
        // listener on the lifecycle cell covers a stop, a graceful shutdown and a cancelled
        // runtime.
        match self.sender.send_until(envelope, actor_ref.closed()).await {
            Ok(()) => {
                actor_ref.increment_sent_count();
                Ok(())
            }
            Err((envelope, MpscSenderError::Cancelled)) => {
                Err(Self::rejected(envelope, actor_ref.lifecycle_state()))
            }
            Err(err) => Err(err.into()),
        }
    }

    /// The actor stopped while the envelope waited for room in a full mailbox. The envelope
    /// goes back to the caller whenever the stop is one a sender may retry after, so a
    /// message is not lost because the actor it was meant for shut down gracefully.
    fn rejected(
        envelope: A::Envelope,
        state: ActorLifecycleState,
    ) -> ErrWithData<A::Envelope, MailboxSenderError> {
        match check_send(state) {
            SendDecision::RejectStopped(reason) => (
                Some(envelope),
                MailboxSenderError::ActorStopped(reason.into()),
            )
                .into(),
            SendDecision::Allow | SendDecision::RejectCancelled => {
                (None, MailboxSenderError::SendingCancelled).into()
            }
        }
    }

    /// Puts the envelope into the mailbox if it has room now. Checks nothing else: the caller
    /// has looked at the lifecycle state.
    ///
    /// # Errors
    ///
    /// Returns the envelope back when the mailbox is full or closed.
    pub fn try_send(&self, envelope: A::Envelope) -> Result<(), A::Envelope> {
        self.sender.try_send(envelope)
    }

    /// Sends a message to the mailbox.
    ///
    /// Arguments
    ///
    /// * `msg` - The message to be sent to the actor.
    /// * `responder` - used to return the result of the message back to the sender or `None` if sender will not wait for the result.
    ///
    /// # Errors
    ///
    /// * `MailboxSenderError` - Underlying error from the sender channel.
    pub async fn send_message<M: Message>(
        &self,
        msg: MessageContext<M>,
        responder: Option<Responder<M>>,
        weak_ctx: &ActorRef<A>,
    ) -> Result<(), ErrWithData<MessageContext<M>, MailboxSenderError>>
    where
        A::Envelope: FromMessage<M>,
    {
        self.send((msg, responder), weak_ctx)
            .await
            .map_err(MailboxSenderError::map_with_data::<A, M>)?;
        Ok(())
    }
}
