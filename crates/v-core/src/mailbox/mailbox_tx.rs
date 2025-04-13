use futures_lite::FutureExt;
use v_async_runtime::{AsyncRuntime, MpscSender, RuntimeMpscSender};

use crate::context::WeakActorContext;
use crate::message::{FromMessage, Message, Responder};
use crate::virtual_actor::VirtualActor;

pub use super::errors::MailboxSenderError;

/// Sender for the mailbox.
pub struct MailboxTx<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    sender: RuntimeMpscSender<R, A::Envelope<R>>,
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
        weak_ctx: &WeakActorContext<R>,
    ) -> Result<(), MailboxSenderError> {
        let Some(ctx) = weak_ctx.upgrade() else {
            return Err(MailboxSenderError::ActorStopped);
        };

        if ctx.graceful_ct().is_cancelled() {
            return Err(MailboxSenderError::ActorStopped);
        }
        if ctx.is_finished() {
            return Err(MailboxSenderError::ActorStopped);
        }
        let cancel = async {
            ctx.runtime_context()
                .ct()
                .wait()
                .or(ctx.ct().wait())
                .or(ctx.graceful_ct().wait())
                .await;
            Result::<(), MailboxSenderError>::Err(MailboxSenderError::ActorStopped)
        };
        let data = async {
            self.sender.send(envelope).await?;
            ctx.increment_sent_count();
            Result::<(), MailboxSenderError>::Ok(())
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
        weak_ctx: &WeakActorContext<R>,
    ) -> Result<(), MailboxSenderError>
    where
        A::Envelope<R>: FromMessage<R, M>,
    {
        let envelope = A::Envelope::from_message(msg, responder);
        self.send_envelope(envelope, weak_ctx).await?;
        Ok(())
    }
}
