use std::sync::{Arc, Weak, atomic::AtomicUsize};

use crossbeam_utils::CachePadded;

use v_verified_core::lifecycle::{LifecycleEvent, LifecycleFlags};

use crate::{
    actor::{Actor, ActorParameters},
    mailbox::{MailboxTx, new_mailbox},
    message::HandleBy,
    runtime::RuntimeRef,
    utils::OnCancel,
    virtual_actor::{ActorName, VirtualActor},
};

use super::life_cycle_state::ActorLifecycleState;

use super::lifecycle_cell::LifecycleCell;
use super::rx_container::RxTakeContainer;
use super::sender::ActorSender;

pub struct Inner<A: VirtualActor> {
    pub(super) id: A::Id,
    pub(super) name: ActorName,
    pub(super) parameters: ActorParameters,
    pub(super) runtime_ref: RuntimeRef,
    pub(super) lifecycle: Arc<LifecycleCell>,
    // Written on every message, by the senders and by the actor. On cache lines of their own,
    // so the writes do not take away the line with the fields every sender reads.
    pub(super) sent_messages: Arc<CachePadded<AtomicUsize>>,
    pub(super) processed_messages: CachePadded<AtomicUsize>,
    pub(super) mailbox_tx: MailboxTx<A>,
    pub(super) mailbox_rx: RxTakeContainer<A>,
}

impl<A: VirtualActor> Inner<A> {
    /// Creates a new [`Inner`].
    pub fn new<LA: Actor<VirtualActor = A>>(
        id: &A::Id,
        parameters: &ActorParameters,
        runtime_ref: &RuntimeRef,
    ) -> Self
    where
        A::Envelope: HandleBy<LA>,
    {
        let mbox_size = parameters.mailbox_size;
        let (mailbox_tx, mailbox_rx) = new_mailbox::<A>(mbox_size);
        let mailbox_rx = RxTakeContainer::new(mailbox_rx);
        let lifecycle = Arc::new(LifecycleCell::new());
        let subscriber: Weak<LifecycleCell> = Arc::downgrade(&lifecycle);
        runtime_ref.ct().subscribe(subscriber as Weak<dyn OnCancel>);
        Self {
            id: id.clone(),
            name: LA::name(),
            parameters: parameters.clone(),
            runtime_ref: runtime_ref.clone(),
            lifecycle,
            sent_messages: Arc::new(CachePadded::new(AtomicUsize::new(0))),
            processed_messages: CachePadded::new(AtomicUsize::new(0)),
            mailbox_tx,
            mailbox_rx,
        }
    }

    /// What a sender needs to put messages into the mailbox while the actor runs.
    pub fn sender(&self) -> ActorSender<A> {
        ActorSender::new(
            self.lifecycle.clone(),
            self.mailbox_tx.clone(),
            self.sent_messages.clone(),
        )
    }

    /// Returns stage of the actor lifecycle.
    pub fn lifecycle_state(&self) -> ActorLifecycleState {
        self.lifecycle.state()
    }

    /// Marks the actor as started.
    pub fn notify_started(&self) {
        self.lifecycle.apply(LifecycleEvent::Start);
    }

    /// Marks the actor task as finished: the actor value no longer exists.
    pub fn notify_finished(&self) {
        self.lifecycle.apply(LifecycleEvent::Finish);
    }

    /// Gracefully shuts down the actor.
    pub fn graceful_shutdown(&self) {
        self.lifecycle.apply(LifecycleEvent::GracefulShutdown);
    }

    /// Stops the actor without waiting for messages to be processed.
    pub fn stop(&self) {
        self.lifecycle.apply(LifecycleEvent::Stop);
    }

    /// Waits for graceful cancellation.
    pub async fn graceful_cancellation(&self) -> bool {
        self.lifecycle.wait_graceful_stopped().await
    }

    /// Waits for context or runtime cancellation: a cancelled runtime stops the actor.
    pub async fn cancellation(&self) {
        let _ = self.lifecycle.wait_stopped().await;
    }

    /// Waits until the mailbox closes; see [`LifecycleCell::wait_closed`].
    pub async fn closed(&self) -> LifecycleFlags {
        self.lifecycle.wait_closed().await
    }
}

impl<A: VirtualActor> Drop for Inner<A> {
    fn drop(&mut self) {
        self.lifecycle.apply(LifecycleEvent::DropContext);
    }
}
