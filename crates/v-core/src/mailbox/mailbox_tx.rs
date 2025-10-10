use futures_lite::FutureExt;
use v_async_runtime::{MpscSender, RuntimeMpscSender};

use crate::DefaultRuntime;
use crate::context::{ActorLifecycleState, ActorRef, MessageContext};
use crate::message::{FromMessage, Message, Responder};
use crate::utils::ErrWithData;
use crate::virtual_actor::VirtualActor;

use super::errors::ActorStoppedReasons;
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

        match lifecycle_state {
            // if context is dropped, return an error
            ActorLifecycleState::ContextDropped => {
                let err =
                    MailboxSenderError::ActorStopped(ActorStoppedReasons::ActorContextDropped);
                return Err((Some(envelope), err).into());
            }
            // If the actor is finished, return an error
            ActorLifecycleState::Finished => {
                let err = MailboxSenderError::ActorStopped(ActorStoppedReasons::ActorTaskFinished);
                return Err((Some(envelope), err).into());
            }
            // If the actor is stopping gracefully, return an error
            ActorLifecycleState::GracefullyStopped => {
                let err = MailboxSenderError::ActorStopped(
                    ActorStoppedReasons::GracefulCancellationRequested,
                );
                return Err((Some(envelope), err).into());
            }
            _ => {}
        }

        let cancel = async {
            actor_ref
                .cancellation()
                .or(actor_ref.graceful_cancellation())
                .await;
            let err = MailboxSenderError::SendingCancelled;
            Err((None, err).into())
        };
        let data = async {
            self.sender.send(envelope).await?;
            actor_ref.increment_sent_count();
            Ok(())
        };
        cancel.or(data).await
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
