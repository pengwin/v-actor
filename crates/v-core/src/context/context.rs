use std::sync::{
    Arc, Weak,
    atomic::{AtomicUsize, Ordering},
};

use futures_lite::FutureExt;

use crate::{
    actor::ActorParameters,
    address::{ActorAddress, LocalActorAddress},
    registry::ActorActivationError,
    runtime::RuntimeContext,
    utils::{CancellationHandle, CancellationToken, Notifier},
    virtual_actor::VirtualActor,
};

/// Weak execution context
pub struct WeakContext {
    inner: Weak<Inner>,
}

impl Clone for WeakContext {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl WeakContext {
    /// Upgrades the weak execution context to a strong execution context
    #[must_use]
    pub fn upgrade(&self) -> Option<ActorExecutionContext> {
        self.inner
            .upgrade()
            .map(|inner| ActorExecutionContext { inner })
    }
}

/// Actor execution context
pub struct ActorExecutionContext {
    inner: Arc<Inner>,
}

impl ActorExecutionContext {
    /// Creates a new execution context
    #[must_use]
    pub fn new(parameters: ActorParameters, runtime_context: &RuntimeContext) -> Self {
        let ch = CancellationHandle::default();
        let graceful_handle = CancellationHandle::default();
        let ct = ch.cancellation_token();
        let graceful_ct = graceful_handle.cancellation_token();
        let inner = Inner {
            parameters,
            runtime_context: runtime_context.clone(),
            ch,
            ct,
            graceful_handle,
            graceful_ct,
            finish_notification: Notifier::default(),
            sent_messages: AtomicUsize::new(0),
            processed_messages: AtomicUsize::new(0),
        };
        Self {
            inner: Arc::new(inner),
        }
    }

    /// Return future to wait for context cancellation
    pub async fn cancellation(&self) {
        self.inner
            .runtime_context
            .ct()
            .wait()
            .or(self.inner.ct.wait())
            .await;
    }

    /// Return future to wait for graceful cancellation
    pub async fn graceful_cancellation(&self) {
        self.inner.graceful_ct.wait().await;
    }

    /// Return true if graceful cancellation is requested
    #[must_use]
    pub fn is_gracefully_cancelled(&self) -> bool {
        self.inner.graceful_ct.is_cancelled()
    }

    /// Returns the runtime context
    #[must_use]
    pub fn runtime_context(&self) -> &RuntimeContext {
        &self.inner.runtime_context
    }

    /// Check if actor is finished
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.inner.finish_notification.is_notified()
    }

    /// Actor parameters
    #[must_use]
    pub fn parameters(&self) -> &ActorParameters {
        &self.inner.parameters
    }

    /// Gracefully shutdowns the actor
    pub fn graceful_shutdown(&self) {
        self.inner.graceful_handle.cancel();
    }

    /// Stops the actor, without waiting for pending messages
    pub fn stop(&self) {
        self.inner.ch.cancel();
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
        self.runtime_context().local_addr(id)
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
        self.runtime_context().addr(id).await
    }

    /// Returns weak execution context
    #[must_use]
    pub fn downgrade(&self) -> WeakContext {
        WeakContext {
            inner: Arc::downgrade(&self.inner),
        }
    }

    /// Returns the number of sent messages
    #[must_use]
    pub fn sent_count(&self) -> usize {
        self.inner.sent_messages.load(Ordering::Acquire)
    }

    /// Returns the number of processed messages
    #[must_use]
    pub fn processed_count(&self) -> usize {
        self.inner.processed_messages.load(Ordering::Acquire)
    }

    /// Parent context
    #[must_use]
    pub fn parent_ctx(&self) -> &RuntimeContext {
        &self.inner.runtime_context
    }

    /// Increments the sent message count
    pub(crate) fn increment_sent_count(&self) {
        self.inner.sent_messages.fetch_add(1, Ordering::Release);
    }

    /// Increments the processed message count
    pub(crate) fn increment_processed_count(&self) {
        self.inner
            .processed_messages
            .fetch_add(1, Ordering::Release);
    }

    /// Waits for the actor to finish
    pub async fn wait_for_finish(&self) {
        self.inner.finish_notification.wait().await;
    }

    pub(crate) fn notify_finish(&self) {
        self.inner.finish_notification.notify();
    }
}

struct Inner {
    parameters: ActorParameters,
    runtime_context: RuntimeContext,
    ch: CancellationHandle,
    ct: CancellationToken,
    graceful_handle: CancellationHandle,
    graceful_ct: CancellationToken,
    finish_notification: Notifier,
    sent_messages: AtomicUsize,
    processed_messages: AtomicUsize,
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.graceful_handle.cancel();
    }
}
