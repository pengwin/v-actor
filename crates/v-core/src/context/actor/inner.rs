use std::sync::atomic::AtomicUsize;

use futures_lite::FutureExt;

use crate::{
    actor::{Actor, ActorParameters},
    mailbox::{MailboxTx, new_mailbox},
    message::HandleBy,
    runtime::RuntimeRef,
    utils::{CancellationHandle, CancellationToken, NotifierHandle},
    virtual_actor::{ActorName, VirtualActor},
};

use super::life_cycle_state::ActorLifecycleState;
use super::rx_container::RxTakeContainer;

pub struct Inner<A: VirtualActor> {
    pub(super) id: A::Id,
    pub(super) name: ActorName,
    pub(super) parameters: ActorParameters,
    pub(super) runtime_ref: RuntimeRef,
    pub(super) ch: CancellationHandle,
    pub(super) ct: CancellationToken,
    pub(super) graceful_handle: CancellationHandle,
    pub(super) graceful_ct: CancellationToken,
    pub(super) start_notification: NotifierHandle,
    pub(super) finish_notification: NotifierHandle,
    pub(super) sent_messages: AtomicUsize,
    pub(super) processed_messages: AtomicUsize,
    pub(super) mailbox_tx: MailboxTx<A>,
    pub(super) mailbox_rx: RxTakeContainer<A>,
}

impl<A: VirtualActor> Inner<A> {
    /// Creates a new [`ActorContext`]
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
        let ch = CancellationHandle::default();
        let graceful_handle = CancellationHandle::default();
        let ct = ch.cancellation_token();
        let graceful_ct = graceful_handle.cancellation_token();
        Self {
            id: id.clone(),
            name: LA::name(),
            parameters: parameters.clone(),
            runtime_ref: runtime_ref.clone(),
            ch,
            ct,
            graceful_handle,
            graceful_ct,
            start_notification: NotifierHandle::default(),
            finish_notification: NotifierHandle::default(),
            sent_messages: AtomicUsize::new(0),
            processed_messages: AtomicUsize::new(0),
            mailbox_tx,
            mailbox_rx,
        }
    }

    /// Returns stage of the actor lifecycle
    pub fn lifecycle_state(&self) -> ActorLifecycleState {
        if self.finish_notification.is_notified() {
            return ActorLifecycleState::Finished;
        }
        if self.ct.is_cancelled() {
            return ActorLifecycleState::Stopped;
        }
        if self.graceful_ct.is_cancelled() {
            return ActorLifecycleState::GracefullyStopped;
        }
        if self.start_notification.is_notified() {
            return ActorLifecycleState::Started;
        }
        ActorLifecycleState::Starting
    }

    /// Gracefully shutdowns the actor
    pub fn graceful_shutdown(&self) {
        self.graceful_handle.cancel();
    }

    /// Stop the actor without waiting for the messages to be processed
    pub fn stop(&self) {
        self.ch.cancel();
    }

    /// Return future to wait for context cancellation
    pub async fn cancellation(&self) {
        self.runtime_ref.ct().wait().or(self.ct.wait()).await;
    }
}

impl<A: VirtualActor> Drop for Inner<A> {
    fn drop(&mut self) {
        self.finish_notification.notify();
        self.graceful_handle.cancel();
        self.ch.cancel();
    }
}
