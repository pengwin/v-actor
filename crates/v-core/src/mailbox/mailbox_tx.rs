use futures_lite::FutureExt;
use v_async_runtime::{AsyncRuntime, MpscSender, RuntimeMpscSender};

use crate::context::WeakActorContext;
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
    pub async fn send_envelope(
        &self,
        envelope: A::Envelope<R>,
        weak_ctx: &WeakActorContext<R, A>,
    ) -> Result<(), ErrWithData<A::Envelope<R>, MailboxSenderError>> {
        let Some(ctx) = weak_ctx.upgrade() else {
            return Err((
                Some(envelope),
                MailboxSenderError::ActorStopped(ActorStoppedReasons::ActorContextDropped),
            )
                .into());
        };

        if ctx.ctx().is_graceful_stopped() {
            return Err((
                Some(envelope),
                MailboxSenderError::ActorStopped(
                    ActorStoppedReasons::GracefulCancellationRequested,
                ),
            )
                .into());
        }
        if ctx.ctx().is_finished() {
            return Err((
                Some(envelope),
                MailboxSenderError::ActorStopped(ActorStoppedReasons::ActorTaskFinished),
            )
                .into());
        }
        let cancel = async {
            ctx.cancellation().or(ctx.graceful_cancellation()).await;
            Result::<(), ErrWithData<_, _>>::Err(
                (None, MailboxSenderError::SendingCancelled).into(),
            )
        };
        let data = async {
            self.sender.send(envelope).await?;
            ctx.ctx().increment_sent_count();
            Result::<(), ErrWithData<_, _>>::Ok(())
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
    pub async fn send<M: Message>(
        &self,
        msg: M,
        responder: Option<Responder<R, M>>,
        weak_ctx: &WeakActorContext<R, A>,
    ) -> Result<(), ErrWithData<M, MailboxSenderError>>
    where
        A::Envelope<R>: FromMessage<R, M>,
    {
        let envelope = A::Envelope::from_message(msg, responder);
        self.send_envelope(envelope, weak_ctx).await.map_err(|e| {
            let msg = e
                .data
                .map(|e| e.try_into_message().ok())
                .and_then(|e| e.map(|(msg, _)| msg));
            ErrWithData::new(e.error, msg)
        })?;
        Ok(())
    }
}
