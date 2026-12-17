use std::sync::{Arc, atomic::AtomicUsize};

use futures_lite::FutureExt;
use v_verified_core::lifecycle::LifecycleEvent;

use crate::{
    actor::{Actor, ActorParameters},
    mailbox::{MailboxTx, new_mailbox},
    message::HandleBy,
    runtime::RuntimeRef,
    virtual_actor::{ActorName, VirtualActor},
};

use super::life_cycle_state::ActorLifecycleState;
use super::lifecycle_cell::LifecycleCell;
use super::rx_container::RxTakeContainer;

pub struct Inner<A: VirtualActor> {
    pub(super) id: A::Id,
    pub(super) name: ActorName,
    pub(super) parameters: ActorParameters,
    pub(super) runtime_ref: RuntimeRef,
    pub(super) lifecycle: Arc<LifecycleCell>,
    pub(super) sent_messages: AtomicUsize,
    pub(super) processed_messages: AtomicUsize,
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
        Self {
            id: id.clone(),
            name: LA::name(),
            parameters: parameters.clone(),
            runtime_ref: runtime_ref.clone(),
            lifecycle: Arc::new(LifecycleCell::new()),
            sent_messages: AtomicUsize::new(0),
            processed_messages: AtomicUsize::new(0),
            mailbox_tx,
            mailbox_rx,
        }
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

    /// Waits for context or runtime cancellation.
    pub async fn cancellation(&self) {
        self.runtime_ref
            .ct()
            .wait()
            .or(self.lifecycle.wait_stopped())
            .await;
    }
}

impl<A: VirtualActor> Drop for Inner<A> {
    fn drop(&mut self) {
        self.lifecycle.apply(LifecycleEvent::DropContext);
    }
}
