use crate::virtual_actor::VirtualActor;

use v_async_runtime::{AsyncRuntime, MpscReceiver, RuntimeMpscReceiver};

/// Receiver for the mailbox.
pub struct MailboxRx<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    receiver: RuntimeMpscReceiver<R, A::Envelope<R>>,
}

impl<R, A> MailboxRx<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    /// Creates a new mailbox receiver from receiver channel.
    ///
    /// # Arguments
    ///
    /// * `receiver` - The receiver channel to receive the envelope from the mailbox.
    pub const fn new(receiver: RuntimeMpscReceiver<R, A::Envelope<R>>) -> Self {
        Self { receiver }
    }

    /// Receives an envelope from the mailbox.
    ///
    /// # Returns
    ///
    /// * The envelope received from the mailbox or `None` if the mailbox is closed.
    pub async fn recv(&mut self) -> Option<A::Envelope<R>> {
        self.receiver.recv().await
    }
}
