use crate::{context::ActorContext, virtual_actor::VirtualActor, DefaultRuntime};

use futures_lite::FutureExt;
use v_async_runtime::{AsyncRuntime, MpscReceiver, RuntimeMpscReceiver};

enum ReceiveResult<T> {
    Cancelled,
    GracefulCancelled,
    Receive(Option<T>),
}

/// Receiver for the mailbox.
pub struct MailboxRx< A>
where
    
    A: VirtualActor,
{
    receiver: RuntimeMpscReceiver<DefaultRuntime, A::Envelope>,
}

impl< A> MailboxRx< A>
where
    
    A: VirtualActor,
{
    /// Creates a new mailbox receiver from receiver channel.
    ///
    /// # Arguments
    ///
    /// * `receiver` - The receiver channel to receive the envelope from the mailbox.
    #[must_use]
    pub const fn new(receiver: RuntimeMpscReceiver<DefaultRuntime, A::Envelope>) -> Self {
        Self { receiver }
    }

    /// Receives an envelope from the mailbox.
    ///
    /// # Returns
    ///
    /// * The envelope received from the mailbox or `None` if the mailbox is closed.
    pub async fn recv(&mut self, ctx: &ActorContext< A>) -> Option<A::Envelope> {
        let result = self.recv_inner(ctx).await;
        match result {
            ReceiveResult::Cancelled => None,
            ReceiveResult::GracefulCancelled => self.receiver.try_recv().ok(),
            ReceiveResult::Receive(data) => data,
        }
    }

    async fn recv_inner(&mut self, ctx: &ActorContext< A>) -> ReceiveResult<A::Envelope> {
        let cancel = async {
            ctx.cancellation().await;
            ReceiveResult::Cancelled
        };
        let graceful_cancel = async {
            ctx.graceful_cancellation().await;
            ReceiveResult::GracefulCancelled
        };
        let data = async {
            let data = self.receiver.recv().await;
            ReceiveResult::Receive(data)
        };
        cancel.or(graceful_cancel).or(data).await
    }
}
