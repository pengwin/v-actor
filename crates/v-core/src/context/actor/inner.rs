use std::sync::{
    Arc,
    atomic::{AtomicU8, AtomicUsize, Ordering},
};

use event_listener::Event;
use futures_lite::FutureExt;
use v_verified_core::lifecycle::{LifecycleEvent, LifecycleFlags};

use crate::{
    actor::{Actor, ActorParameters},
    mailbox::{MailboxTx, new_mailbox},
    message::HandleBy,
    runtime::RuntimeRef,
    virtual_actor::{ActorName, VirtualActor},
};

use super::life_cycle_state::ActorLifecycleState;
use super::rx_container::RxTakeContainer;

/// Typed atomic wrapper over [`AtomicU8`] storing [`LifecycleFlags`].
struct AtomicLifecycleFlags(AtomicU8);

impl AtomicLifecycleFlags {
    fn new(flags: LifecycleFlags) -> Self {
        Self(AtomicU8::new(flags.into()))
    }

    fn load(&self, ordering: Ordering) -> LifecycleFlags {
        self.0.load(ordering).into()
    }

    fn fetch_or(&self, mask: LifecycleFlags, ordering: Ordering) -> LifecycleFlags {
        self.0.fetch_or(mask.into(), ordering).into()
    }
}

impl From<LifecycleFlags> for AtomicLifecycleFlags {
    fn from(flags: LifecycleFlags) -> Self {
        Self::new(flags)
    }
}

impl From<AtomicU8> for AtomicLifecycleFlags {
    fn from(atomic: AtomicU8) -> Self {
        Self(atomic)
    }
}

/// Atomic lifecycle bitmask cell with race-free async waiters.
pub struct LifecycleCell {
    flags: AtomicLifecycleFlags,
    changed: Event,
}

impl LifecycleCell {
    pub fn new() -> Self {
        Self {
            flags: LifecycleFlags::new().into(),
            changed: Event::new(),
        }
    }

    pub fn state(&self) -> ActorLifecycleState {
        self.flags.load(Ordering::Acquire).resolve()
    }

    pub fn apply(&self, event: LifecycleEvent) {
        let mask = event.mask();
        let prev = self.flags.fetch_or(mask, Ordering::AcqRel);
        if !prev.contains(mask) {
            self.changed.notify(usize::MAX);
        }
    }

    /// Waits until any flag in `target | abort` is set.
    /// Returns `true` if any flag in `target` is set, `false` otherwise.
    pub async fn wait_for(&self, target: LifecycleFlags, abort: LifecycleFlags) -> bool {
        let watch = target | abort;
        loop {
            let current = self.flags.load(Ordering::Acquire);
            if current.intersects(watch) {
                return current.intersects(target);
            }
            let listener = self.changed.listen();
            let current = self.flags.load(Ordering::Acquire);
            if current.intersects(watch) {
                return current.intersects(target);
            }
            listener.await;
        }
    }

    pub async fn wait_started(&self) -> bool {
        self.wait_for(LifecycleFlags::STARTED, LifecycleFlags::CONTEXT_DROPPED)
            .await
    }

    pub async fn wait_graceful_stopped(&self) -> bool {
        self.wait_for(
            LifecycleFlags::GRACEFUL_STOPPED,
            LifecycleFlags::CONTEXT_DROPPED,
        )
        .await
    }

    pub async fn wait_stopped(&self) -> bool {
        self.wait_for(LifecycleFlags::STOPPED, LifecycleFlags::CONTEXT_DROPPED)
            .await
    }

    /// Waits until the instance no longer exists: its task finished or its context was
    /// dropped. A requested stop is not enough, the actor may still be handling a message.
    pub async fn wait_released(&self) {
        let _ = self
            .wait_for(
                LifecycleFlags::FINISHED | LifecycleFlags::CONTEXT_DROPPED,
                LifecycleFlags::EMPTY,
            )
            .await;
    }
}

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
