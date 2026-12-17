use super::{MailboxRx, MailboxTx};
use crate::{DefaultRuntime, virtual_actor::VirtualActor};
use v_async_runtime::{AsyncRuntime, MpscChannel, RuntimeMpscReceiver, RuntimeMpscSender};

/// Creates a new mailbox for actor.
///
/// # Arguments
///
/// * `size` - The size of the mailbox.
///
/// # Returns
///
/// * A tuple containing the mailbox sender and receiver.
#[must_use]
pub fn new_mailbox<A>(size: usize) -> (MailboxTx<A>, MailboxRx<A>)
where
    A: VirtualActor,
{
    let capacity = v_verified_core::executor_start::mailbox_capacity(size);
    let (sender, receiver) = channel::<A::Envelope>(capacity);
    (MailboxTx::new(sender), MailboxRx::new(receiver))
}

fn channel<T: Send>(
    size: usize,
) -> (
    RuntimeMpscSender<DefaultRuntime, T>,
    RuntimeMpscReceiver<DefaultRuntime, T>,
) {
    let (sender, receiver) =
        <<DefaultRuntime as AsyncRuntime>::MpscChannel<T> as MpscChannel<T>>::channel(size);
    (sender, receiver)
}
