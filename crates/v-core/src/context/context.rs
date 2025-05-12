use std::sync::{
    Arc, Weak,
    atomic::{AtomicUsize, Ordering},
};

use futures_lite::FutureExt;
use v_async_runtime::AsyncRuntime;

use crate::{
    actor::ActorParameters,
    address::{ActorAddress, LocalActorAddress},
    registry::ActorActivationError,
    utils::{CancellationToken, Notifier},
    virtual_actor::VirtualActor,
};

use super::RuntimeContext;

/// Weak execution context
pub struct WeakContext<R: AsyncRuntime> {
    inner: Weak<Inner<R>>,
}

impl<R: AsyncRuntime> Clone for WeakContext<R> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<R: AsyncRuntime> WeakContext<R> {
    /// Upgrades the weak execution context to a strong execution context
    #[must_use]
    pub fn upgrade(&self) -> Option<Context<R>> {
        self.inner.upgrade().map(|inner| Context { inner })
    }
}

/// Actor execution context
pub struct Context<R: AsyncRuntime> {
    inner: Arc<Inner<R>>,
}

impl<R: AsyncRuntime> Context<R> {
    /// Creates a new execution context
    #[must_use]
    pub(super) fn new(parameters: ActorParameters, runtime_context: &RuntimeContext<R>) -> Self {
        let inner = Inner {
            parameters,
            runtime_context: runtime_context.clone(),
            ct: CancellationToken::<R>::default(),
            graceful_ct: CancellationToken::<R>::default(),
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
    pub fn is_graceful_canceled(&self) -> bool {
        self.inner.graceful_ct.is_cancelled()
    }

    /// Returns the runtime context
    #[must_use]
    pub(crate) fn runtime_context(&self) -> &RuntimeContext<R> {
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

    /// Check if actor is stopped
    #[must_use]
    pub(crate) fn is_graceful_stopped(&self) -> bool {
        self.inner.graceful_ct.is_cancelled()
    }

    /// Gracefully shutdowns the actor
    pub fn graceful_shutdown(&self) {
        self.inner.graceful_ct.cancel();
    }

    /// Stops the actor, without waiting for pending messages
    pub fn stop(&self) {
        self.inner.ct.cancel();
    }

    /// Returns a locally activated actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub fn local_addr<A>(&self, id: &A::Id) -> Result<LocalActorAddress<R, A>, ActorActivationError>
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
    pub async fn addr<A>(&self, id: &A::Id) -> Result<ActorAddress<R, A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        self.runtime_context().addr(id).await
    }

    /// Returns weak execution context
    #[must_use]
    pub fn downgrade(&self) -> WeakContext<R> {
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
    pub fn parent_ctx(&self) -> &RuntimeContext<R> {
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

struct Inner<R: AsyncRuntime> {
    parameters: ActorParameters,
    runtime_context: RuntimeContext<R>,
    ct: CancellationToken<R>,
    graceful_ct: CancellationToken<R>,
    finish_notification: Notifier<R>,
    sent_messages: AtomicUsize,
    processed_messages: AtomicUsize,
}

impl<R: AsyncRuntime> Drop for Inner<R> {
    fn drop(&mut self) {
        self.graceful_ct.cancel();
    }
}
