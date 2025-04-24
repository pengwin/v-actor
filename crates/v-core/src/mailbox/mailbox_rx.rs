use crate::{context::ActorContext, virtual_actor::VirtualActor};

use futures_lite::FutureExt;
use v_async_runtime::{AsyncRuntime, MpscReceiver, RuntimeMpscReceiver};

enum ReceiveResult<T> {
    Cancelled,
    GracefulCancelled,
    Receive(Option<T>),
}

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
    pub async fn recv(&mut self, ctx: &ActorContext<R, A>) -> Option<A::Envelope<R>> {
        let result = self.recv_inner(ctx).await;
        match result {
            ReceiveResult::Cancelled => None,
            ReceiveResult::GracefulCancelled => self.receiver.try_recv().ok(),
            ReceiveResult::Receive(data) => data,
        }
    }

    async fn recv_inner(&mut self, ctx: &ActorContext<R, A>) -> ReceiveResult<A::Envelope<R>> {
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
