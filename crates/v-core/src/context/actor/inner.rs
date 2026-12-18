use std::sync::atomic::AtomicUsize;

use crossbeam_utils::CachePadded;

use v_verified_core::lifecycle::{LifecycleEvent, LifecycleFlags};

use crate::{
    actor::{Actor, ActorParameters},
    mailbox::new_mailbox,
    message::HandleBy,
    runtime::RuntimeRef,
    virtual_actor::{ActorName, VirtualActor},
};

use super::life_cycle_state::ActorLifecycleState;

use super::rx_container::RxTakeContainer;
use super::sender::ActorSender;

pub struct Inner<A: VirtualActor> {
    pub(super) id: A::Id,
    pub(super) name: ActorName,
    pub(super) parameters: ActorParameters,
    pub(super) runtime_ref: RuntimeRef,
    pub(super) sender: ActorSender<A>,
    // Written by the actor on every message: on cache lines of its own, away from what the
    // senders read.
    pub(super) processed_messages: CachePadded<AtomicUsize>,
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
        let sender = ActorSender::new(mailbox_tx, runtime_ref.ct());
        Self {
            id: id.clone(),
            name: LA::name(),
            parameters: parameters.clone(),
            runtime_ref: runtime_ref.clone(),
            sender,
            processed_messages: CachePadded::new(AtomicUsize::new(0)),
            mailbox_rx,
        }
    }

    /// What a sender needs to put messages into the mailbox while the actor runs.
    pub fn sender(&self) -> ActorSender<A> {
        self.sender.clone()
    }

    /// Returns stage of the actor lifecycle.
    pub fn lifecycle_state(&self) -> ActorLifecycleState {
        self.sender.lifecycle().state()
    }

    /// Marks the actor as started.
    pub fn notify_started(&self) {
        self.sender.lifecycle().apply(LifecycleEvent::Start);
    }

    /// Marks the actor task as finished: the actor value no longer exists.
    pub fn notify_finished(&self) {
        self.sender.lifecycle().apply(LifecycleEvent::Finish);
    }

    /// Gracefully shuts down the actor.
    pub fn graceful_shutdown(&self) {
        self.sender
            .lifecycle()
            .apply(LifecycleEvent::GracefulShutdown);
    }

    /// Stops the actor without waiting for messages to be processed.
    pub fn stop(&self) {
        self.sender.lifecycle().apply(LifecycleEvent::Stop);
    }

    /// Waits for graceful cancellation.
    pub async fn graceful_cancellation(&self) -> bool {
        self.sender.lifecycle().wait_graceful_stopped().await
    }

    /// Waits for context or runtime cancellation: a cancelled runtime stops the actor.
    pub async fn cancellation(&self) {
        let _ = self.sender.lifecycle().wait_stopped().await;
    }

    /// The lifecycle flags set so far.
    pub fn lifecycle_flags(&self) -> LifecycleFlags {
        self.sender.lifecycle().flags()
    }

    /// Registers the mailbox receiver to be woken on the next lifecycle change.
    pub fn register_receiver(&self, waker: &std::task::Waker) {
        self.sender.lifecycle().register_receiver(waker);
    }
}

impl<A: VirtualActor> Drop for Inner<A> {
    fn drop(&mut self) {
        self.sender.lifecycle().apply(LifecycleEvent::DropContext);
    }
}
