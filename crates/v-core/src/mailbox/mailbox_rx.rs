use crate::{
    DefaultRuntime,
    context::{ActorContext, ActorLifecycleState},
    virtual_actor::VirtualActor,
};

use std::{future::poll_fn, task::Poll};

use futures_lite::FutureExt;
use v_async_runtime::{MpscReceiver, RuntimeMpscReceiver};
use v_verified_core::lifecycle::LifecycleFlags;

enum ReceiveResult<T> {
    Cancelled,
    GracefulCancelled,
    Receive(Option<T>),
}

/// Receiver for the mailbox.
pub struct MailboxRx<A>
where
    A: VirtualActor,
{
    receiver: RuntimeMpscReceiver<DefaultRuntime, A::Envelope>,
}

impl<A> MailboxRx<A>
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
    pub async fn recv(&mut self, ctx: &ActorContext<A>) -> Option<A::Envelope> {
        // A running actor takes what is already in the mailbox without listening for a
        // stop: the state is checked first, so a stop still wins over waiting messages.
        if Self::is_running(ctx.lifecycle_state())
            && let Ok(envelope) = self.receiver.try_recv()
        {
            return Some(envelope);
        }
        let result = self.recv_inner(ctx).await;
        match result {
            ReceiveResult::Cancelled => None,
            ReceiveResult::GracefulCancelled => {
                // Closed before the last look, so a sender that saw the actor running still
                // cannot put a message in after it: the send fails and the sender gets the
                // message back to retry. What is already in the mailbox is still handled.
                self.receiver.close();
                self.receiver.try_recv().ok()
            }
            ReceiveResult::Receive(data) => data,
        }
    }

    const fn is_running(state: ActorLifecycleState) -> bool {
        matches!(
            state,
            ActorLifecycleState::Starting | ActorLifecycleState::Started
        )
    }

    async fn recv_inner(&mut self, ctx: &ActorContext<A>) -> ReceiveResult<A::Envelope> {
        // The lifecycle wakes this task through one registered waker, so a wait costs no
        // listener; a stop wins over a graceful shutdown, which still lets the actor take
        // what is already in the mailbox.
        let closed = poll_fn(|cx| {
            ctx.register_receiver(cx.waker());
            let flags = ctx.lifecycle_flags();
            if flags.intersects(LifecycleFlags::STOPPED | LifecycleFlags::CONTEXT_DROPPED) {
                Poll::Ready(ReceiveResult::Cancelled)
            } else if flags.intersects(LifecycleFlags::GRACEFUL_STOPPED) {
                Poll::Ready(ReceiveResult::GracefulCancelled)
            } else {
                Poll::Pending
            }
        });
        let data = async { ReceiveResult::Receive(self.receiver.recv().await) };
        closed.or(data).await
    }
}
