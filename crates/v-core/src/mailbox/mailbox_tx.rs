use v_async_runtime::{AsyncRuntime, MpscSender, RuntimeMpscSender};

use crate::message::{FromMessage, Message};
use crate::utils::PromiseResolver;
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
    pub async fn send_envelope(&self, envelope: A::Envelope<R>) -> Result<(), MailboxSenderError> {
        self.sender.send(envelope).await?;
        Ok(())
    }

    /// Sends a message to the mailbox.
    ///
    /// Arguments
    ///
    /// * `msg` - The message to be sent to the actor.
    /// * `sender` - The sender channel to send the result of the message back to the sender or `None` if sender will not wait for the result.
    /// 
    /// # Errors
    /// 
    /// * `MailboxSenderError` - Underlying error from the sender channel.
    pub async fn send<M: Message>(
        &self,
        msg: M,
        sender: Option<PromiseResolver<R, M::Result>>,
    ) -> Result<(), MailboxSenderError>
    where
        A::Envelope<R>: FromMessage<R, M>,
    {
        let envelope = A::Envelope::from_message(msg, sender);
        self.send_envelope(envelope).await?;
        Ok(())
    }
}
