//! Mailbox module
//!
//! This module provides the mailbox implementation for the `v-actor` framework.

mod errors;
mod mailbox_rx;
mod mailbox_tx;

use v_async_runtime::{AsyncRuntime, MpscChannel, RuntimeMpscReceiver, RuntimeMpscSender};

use crate::virtual_actor::VirtualActor;

pub use errors::{ActorStoppedReasons, MailboxSenderError};
pub use mailbox_rx::MailboxRx;
pub use mailbox_tx::MailboxTx;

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
pub fn new_mailbox<R, A>(size: usize) -> (MailboxTx<R, A>, MailboxRx<R, A>)
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    let (sender, receiver) = channel::<R, A::Envelope<R>>(size);
    (MailboxTx::new(sender), MailboxRx::new(receiver))
}

fn channel<R: AsyncRuntime, T: Send>(
    size: usize,
) -> (RuntimeMpscSender<R, T>, RuntimeMpscReceiver<R, T>) {
    let (sender, receiver) = <DefaultRuntime::MpscChannel<T> as MpscChannel<T>>::channel(size);
    (sender, receiver)
}
