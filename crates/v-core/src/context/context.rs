use std::sync::atomic::{AtomicUsize, Ordering};

use futures_lite::FutureExt;

use crate::{
    actor::ActorParameters,
    address::{ActorAddress, LocalActorAddress},
    registry::ActorActivationError,
    runtime::RuntimeRef,
    utils::{CancellationHandle, CancellationToken, Notifier},
    virtual_actor::VirtualActor,
};

/// Actor execution context
pub struct ActorExecutionContext {
    parameters: ActorParameters,
    runtime_ref: RuntimeRef,
    ch: CancellationHandle,
    ct: CancellationToken,
    graceful_handle: CancellationHandle,
    graceful_ct: CancellationToken,
    finish_notification: Notifier,
    sent_messages: AtomicUsize,
    processed_messages: AtomicUsize,
}

impl ActorExecutionContext {
    /// Creates a new execution context
    #[must_use]
    pub fn new(parameters: ActorParameters, runtime_ref: &RuntimeRef) -> Self {
        let ch = CancellationHandle::default();
        let graceful_handle = CancellationHandle::default();
        let ct = ch.cancellation_token();
        let graceful_ct = graceful_handle.cancellation_token();
        Self {
            parameters,
            runtime_ref: runtime_ref.clone(),
            ch,
            ct,
            graceful_handle,
            graceful_ct,
            finish_notification: Notifier::default(),
            sent_messages: AtomicUsize::new(0),
            processed_messages: AtomicUsize::new(0),
        }
    }

    /// Return future to wait for context cancellation
    pub async fn cancellation(&self) {
        self.runtime_ref.ct().wait().or(self.ct.wait()).await;
    }

    /// Return future to wait for graceful cancellation
    pub async fn graceful_cancellation(&self) {
        self.graceful_ct.wait().await;
    }

    /// Return true if graceful cancellation is requested
    #[must_use]
    pub fn is_gracefully_cancelled(&self) -> bool {
        self.graceful_ct.is_cancelled()
    }

    /// Returns the runtime context
    #[must_use]
    pub fn runtime_ref(&self) -> &RuntimeRef {
        &self.runtime_ref
    }

    /// Check if actor is finished
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.finish_notification.is_notified()
    }

    /// Actor parameters
    #[must_use]
    pub fn parameters(&self) -> &ActorParameters {
        &self.parameters
    }

    /// Gracefully shutdowns the actor
    pub fn graceful_shutdown(&self) {
        self.graceful_handle.cancel();
    }

    /// Stops the actor, without waiting for pending messages
    pub fn stop(&self) {
        self.ch.cancel();
    }

    /// Returns a locally activated actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub fn local_addr<A>(&self, id: &A::Id) -> Result<LocalActorAddress<A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        self.runtime_ref().local_addr(id)
    }

    /// Returns a actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub async fn addr<A>(&self, id: &A::Id) -> Result<ActorAddress<A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        self.runtime_ref().addr(id).await
    }

    /// Returns the number of sent messages
    #[must_use]
    pub fn sent_count(&self) -> usize {
        self.sent_messages.load(Ordering::Acquire)
    }

    /// Returns the number of processed messages
    #[must_use]
    pub fn processed_count(&self) -> usize {
        self.processed_messages.load(Ordering::Acquire)
    }

    /// Increments the sent message count
    pub(crate) fn increment_sent_count(&self) {
        self.sent_messages.fetch_add(1, Ordering::Release);
    }

    /// Increments the processed message count
    pub(crate) fn increment_processed_count(&self) {
        self.processed_messages.fetch_add(1, Ordering::Release);
    }

    /// Waits for the actor to finish
    pub async fn wait_for_finish(&self) {
        self.finish_notification.wait().await;
    }

    pub(crate) fn notify_finish(&self) {
        self.finish_notification.notify();
    }
}

impl Drop for ActorExecutionContext {
    fn drop(&mut self) {
        self.graceful_handle.cancel();
    }
}