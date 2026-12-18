use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use crossbeam_utils::CachePadded;
use v_verified_core::lifecycle::{SendDecision, check_send};

use crate::{mailbox::MailboxTx, virtual_actor::VirtualActor};

use super::lifecycle_cell::LifecycleCell;

/// What it takes to put a message into the mailbox of a running actor.
///
/// Holds the lifecycle cell and the mailbox, not the actor context: the context still drops
/// when its task ends, and the cell then reports it. Kept by an address, it lets a send skip the
/// reference count of the context, which every sender of the actor would write.
pub struct ActorSender<A: VirtualActor> {
    lifecycle: Arc<LifecycleCell>,
    mailbox_tx: MailboxTx<A>,
    sent_messages: Arc<CachePadded<AtomicUsize>>,
}

impl<A: VirtualActor> ActorSender<A> {
    pub(super) const fn new(
        lifecycle: Arc<LifecycleCell>,
        mailbox_tx: MailboxTx<A>,
        sent_messages: Arc<CachePadded<AtomicUsize>>,
    ) -> Self {
        Self {
            lifecycle,
            mailbox_tx,
            sent_messages,
        }
    }

    /// Puts the envelope into the mailbox if the actor takes messages and the mailbox has room.
    ///
    /// # Errors
    ///
    /// Returns the envelope back otherwise, for the path that waits and reports why.
    pub fn try_send(&self, envelope: A::Envelope) -> Result<(), A::Envelope> {
        if check_send(self.lifecycle.state()) != SendDecision::Allow {
            return Err(envelope);
        }
        self.mailbox_tx.try_send(envelope)?;
        self.sent_messages.fetch_add(1, Ordering::Release);
        Ok(())
    }

    /// Whether the actor is gone for good.
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        self.lifecycle.state().is_terminal()
    }
}

impl<A: VirtualActor> Clone for ActorSender<A> {
    fn clone(&self) -> Self {
        Self {
            lifecycle: Arc::clone(&self.lifecycle),
            mailbox_tx: self.mailbox_tx.clone(),
            sent_messages: Arc::clone(&self.sent_messages),
        }
    }
}
