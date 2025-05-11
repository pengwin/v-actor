use futures_lite::FutureExt;
use v_async_runtime::{AsyncRuntime, MpscSender, RuntimeMpscSender};

use crate::context::{MessageContext, WeakActorContext};
use crate::message::{FromMessage, Message, Responder};
use crate::utils::ErrWithData;
use crate::virtual_actor::VirtualActor;

use super::errors::ActorStoppedReasons;
use super::errors::MailboxSenderError;

/// Sender for the mailbox.
pub struct MailboxTx<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    sender: RuntimeMpscSender<R, A::Envelope<R>>,
}

impl<R, A> Clone for MailboxTx<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    fn clone(&self) -> Self {
        Self {
            sender: self.sender.clone(),
        }
    }
}

impl<R, A> MailboxTx<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    /// Creates a new mailbox sender from sender channel.
    pub const fn new(sender: RuntimeMpscSender<R, A::Envelope<R>>) -> Self {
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
        weak_ctx: &WeakActorContext<R, A>,
    ) -> Result<(), ErrWithData<A::Envelope<R>, MailboxSenderError>>
    where
        E: Into<A::Envelope<R>>,
    {
        let envelope = envelope.into();
        let Some(ctx) = weak_ctx.upgrade() else {
            let err = MailboxSenderError::ActorStopped(ActorStoppedReasons::ActorContextDropped);
            return Err((Some(envelope), err).into());
        };

        if ctx.ctx().is_graceful_stopped() {
            let err = MailboxSenderError::ActorStopped(
                ActorStoppedReasons::GracefulCancellationRequested,
            );
            return Err((Some(envelope), err).into());
        }
        if ctx.ctx().is_finished() {
            let err = MailboxSenderError::ActorStopped(ActorStoppedReasons::ActorTaskFinished);
            return Err((Some(envelope), err).into());
        }
        let cancel = async {
            ctx.cancellation().or(ctx.graceful_cancellation()).await;
            let err = MailboxSenderError::SendingCancelled;
            Err((None, err).into())
        };
        let data = async {
            self.sender.send(envelope).await?;
            ctx.ctx().increment_sent_count();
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
        msg: MessageContext<R, M>,
        responder: Option<Responder<R, M>>,
        weak_ctx: &WeakActorContext<R, A>,
    ) -> Result<(), ErrWithData<MessageContext<R, M>, MailboxSenderError>>
    where
        A::Envelope<R>: FromMessage<R, M>,
    {
        self.send((msg, responder), weak_ctx)
            .await
            .map_err(MailboxSenderError::map_with_data::<R, A, M>)?;
        Ok(())
    }
}
