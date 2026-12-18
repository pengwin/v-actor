use std::sync::{
    Arc, Weak,
    atomic::{AtomicUsize, Ordering},
};

use crossbeam_utils::CachePadded;
use v_verified_core::lifecycle::{LifecycleEvent, SendDecision, check_send};

use crate::{
    mailbox::MailboxTx,
    utils::{CancellationToken, OnCancel},
    virtual_actor::VirtualActor,
};

use super::lifecycle_cell::LifecycleCell;

/// The part of an actor that its senders use, in one allocation.
struct Shared<A: VirtualActor> {
    lifecycle: LifecycleCell,
    mailbox_tx: MailboxTx<A>,
    // Written on every message by the senders. On cache lines of its own, so the writes do not
    // take away the line with the fields every sender reads.
    sent_messages: CachePadded<AtomicUsize>,
}

impl<A: VirtualActor> OnCancel for Shared<A> {
    fn on_cancel(&self) {
        self.lifecycle.apply(LifecycleEvent::Stop);
    }
}

/// What it takes to put a message into the mailbox of a running actor: its lifecycle cell, its
/// mailbox and its sent counter.
///
/// Shared by the actor context and the addresses that send to it, not the context itself: the
/// context still drops when its task ends, and the cell then reports it. Kept by an address, it
/// lets a send skip the reference count of the context, which every sender would write.
pub struct ActorSender<A: VirtualActor> {
    shared: Arc<Shared<A>>,
}

impl<A: VirtualActor> Clone for ActorSender<A> {
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
        }
    }
}

impl<A: VirtualActor> ActorSender<A> {
    /// Creates the sender of a new actor, stopped when the runtime of `ct` is cancelled.
    pub(super) fn new(mailbox_tx: MailboxTx<A>, ct: &CancellationToken) -> Self {
        let shared = Arc::new(Shared {
            lifecycle: LifecycleCell::new(),
            mailbox_tx,
            sent_messages: CachePadded::new(AtomicUsize::new(0)),
        });
        let subscriber: Weak<Shared<A>> = Arc::downgrade(&shared);
        ct.subscribe(subscriber as Weak<dyn OnCancel>);
        Self { shared }
    }

    /// Puts the envelope into the mailbox if the actor takes messages and the mailbox has room.
    ///
    /// # Errors
    ///
    /// Returns the envelope back otherwise, for the path that waits and reports why.
    pub fn try_send(&self, envelope: A::Envelope) -> Result<(), A::Envelope> {
        if check_send(self.shared.lifecycle.state()) != SendDecision::Allow {
            return Err(envelope);
        }
        self.shared.mailbox_tx.try_send(envelope)?;
        self.count_sent();
        Ok(())
    }

    /// Whether the actor is gone for good.
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        self.shared.lifecycle.state().is_terminal()
    }

    /// Waits until the actor has started, or its context is dropped without that. The flags
    /// stay set, so an actor that started and already ended still counts as started.
    pub(crate) async fn wait_started(&self) -> bool {
        self.shared.lifecycle.wait_started().await
    }

    pub(super) fn lifecycle(&self) -> &LifecycleCell {
        &self.shared.lifecycle
    }

    pub(super) fn mailbox_tx(&self) -> &MailboxTx<A> {
        &self.shared.mailbox_tx
    }

    pub(super) fn sent_messages(&self) -> usize {
        self.shared.sent_messages.load(Ordering::Acquire)
    }

    pub(super) fn count_sent(&self) {
        self.shared.sent_messages.fetch_add(1, Ordering::Release);
    }
}
