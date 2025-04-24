use std::sync::{
    Arc, Weak,
    atomic::{AtomicUsize, Ordering},
};

use futures_lite::FutureExt;
use v_async_runtime::AsyncRuntime;

use crate::{
    actor::ActorParameters,
    local_address::LocalActorAddress,
    registry::ActorActivationError,
    utils::{CancellationToken, Notifier},
    virtual_actor::{ActorName, VirtualActor},
};

use super::RuntimeContext;

/// Weak actor context
pub struct WeakActorContext<R: AsyncRuntime> {
    inner: Weak<Inner<R>>,
}

impl<R: AsyncRuntime> Clone for WeakActorContext<R> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<R: AsyncRuntime> WeakActorContext<R> {
    /// Upgrades the weak actor context to a strong actor context
    #[must_use]
    pub fn upgrade(&self) -> Option<ActorContext<R>> {
        self.inner.upgrade().map(|inner| ActorContext { inner })
    }

    /// Returns the actor name for which this context was created
    #[must_use]
    pub fn name(&self) -> Option<ActorName> {
        self.inner.upgrade().map(|inner| inner.actor_name)
    }
}

/// Actor context
pub struct ActorContext<R: AsyncRuntime> {
    inner: Arc<Inner<R>>,
}

impl<R: AsyncRuntime> ActorContext<R> {
    /// Creates a new actor context
    #[must_use]
    pub(super) fn new(
        actor_name: ActorName,
        parameters: ActorParameters,
        runtime_context: &RuntimeContext<R>,
    ) -> Self {
        let inner = Inner {
            actor_name,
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

    /// Returns the runtime context
    #[allow(clippy::missing_const_for_fn)]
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
    #[allow(clippy::missing_const_for_fn)]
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

    /// Returns an actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub fn addr<A>(&self, id: A::Id) -> Result<LocalActorAddress<R, A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        self.runtime_context().addr(id)
    }

    /// Returns weak actor context
    #[must_use]
    pub fn downgrade(&self) -> WeakActorContext<R> {
        WeakActorContext {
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
    actor_name: ActorName,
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
