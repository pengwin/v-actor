use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::ActorParameters,
    local_address::{LocalActorAddress, OnActorActivation},
    registry::{ActorActivationError, VirtualActorRegistry},
    utils::Notifier,
    virtual_actor::{ActorName, VirtualActor},
};

use super::{RuntimeContext, cancellation::CancellationToken};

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
        registry: &VirtualActorRegistry<R>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner::new(
                actor_name,
                parameters,
                runtime_context,
                registry,
            )),
        }
    }

    /// Returns the runtime context
    #[allow(clippy::missing_const_for_fn)]
    #[must_use]
    pub fn runtime_context(&self) -> &RuntimeContext<R> {
        self.inner.runtime_context()
    }

    /// Returns the cancellation token
    #[allow(clippy::missing_const_for_fn)]
    #[must_use]
    pub(crate) fn ct(&self) -> &CancellationToken<R> {
        self.inner.ct()
    }

    /// Returns the graceful cancellation token
    #[allow(clippy::missing_const_for_fn)]
    #[must_use]
    pub(crate) fn graceful_ct(&self) -> &CancellationToken<R> {
        self.inner.graceful_ct()
    }

    /// Set actor as finished
    pub(crate) fn set_finished(&self) {
        self.inner.set_finished();
    }

    /// Check if actor is finished
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.inner.is_finished()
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
        self.inner.is_graceful_stopped()
    }

    /// Gracefully shutdowns the actor
    pub fn graceful_shutdown(&self) {
        self.inner.graceful_shutdown();
    }

    /// Stops the actor, without waiting for pending messages
    pub fn stop(&self) {
        self.inner.stop();
    }

    /// Returns an actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub fn addr<A>(
        &self,
        id: A::Id,
        on_activation: OnActorActivation<R>,
    ) -> Result<LocalActorAddress<R, A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        self.inner
            .addr::<A>(id, self.runtime_context(), on_activation)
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
        self.inner.sent_count()
    }

    /// Returns the number of processed messages
    #[must_use]
    pub fn processed_count(&self) -> usize {
        self.inner.processed_count()
    }

    /// Increments the sent message count
    pub(crate) fn increment_sent_count(&self) {
        self.inner.increment_sent_count();
    }

    /// Increments the processed message count
    pub(crate) fn increment_processed_count(&self) {
        self.inner.increment_processed_count();
    }

    /// Waits for the actor to finish
    pub async fn wait_for_finish(&self) {
        self.inner.wait_for_finish().await;
    }

    pub(crate) fn notify_finish(&self) {
        self.inner.notify_finish();
    }
}

struct Inner<R: AsyncRuntime> {
    _actor_name: ActorName,
    parameters: ActorParameters,
    actor_registry: VirtualActorRegistry<R>,
    runtime_context: RuntimeContext<R>,
    ct: CancellationToken<R>,
    graceful_ct: CancellationToken<R>,
    is_finished: AtomicBool,
    finish_notification: Notifier<R>,
    sent_messages: AtomicUsize,
    processed_messages: AtomicUsize,
}

impl<R: AsyncRuntime> Inner<R> {
    /// Creates a new actor context
    #[must_use]
    pub fn new(
        actor_name: ActorName,
        parameters: ActorParameters,
        runtime_context: &RuntimeContext<R>,
        registry: &VirtualActorRegistry<R>,
    ) -> Self {
        Self {
            _actor_name: actor_name,
            parameters,
            runtime_context: runtime_context.clone(),
            ct: CancellationToken::<R>::default(),
            graceful_ct: CancellationToken::<R>::default(),
            is_finished: AtomicBool::new(false),
            actor_registry: registry.clone(),
            finish_notification: Notifier::default(),
            sent_messages: AtomicUsize::new(0),
            processed_messages: AtomicUsize::new(0),
        }
    }

    /// Returns the runtime context
    #[allow(clippy::missing_const_for_fn)]
    #[must_use]
    pub fn runtime_context(&self) -> &RuntimeContext<R> {
        &self.runtime_context
    }

    /// Returns the cancellation token
    #[allow(clippy::missing_const_for_fn)]
    #[must_use]
    pub fn ct(&self) -> &CancellationToken<R> {
        &self.ct
    }

    #[allow(clippy::missing_const_for_fn)]
    #[must_use]
    pub fn graceful_ct(&self) -> &CancellationToken<R> {
        &self.graceful_ct
    }

    /// Set actor as finished
    pub fn set_finished(&self) {
        self.is_finished.store(true, Ordering::SeqCst);
    }

    /// Check if actor is finished
    pub fn is_finished(&self) -> bool {
        self.is_finished.load(Ordering::SeqCst)
    }

    /// Check if actor is graceful stopped
    pub fn is_graceful_stopped(&self) -> bool {
        self.graceful_ct.is_cancelled()
    }

    /// Gracefully shutdowns the actor
    pub fn graceful_shutdown(&self) {
        self.graceful_ct().cancel();
    }

    pub fn stop(&self) {
        self.ct.cancel();
    }

    pub fn addr<A>(
        &self,
        id: A::Id,
        runtime_ctx: &RuntimeContext<R>,
        on_activation: OnActorActivation<R>,
    ) -> Result<LocalActorAddress<R, A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        self.actor_registry
            .addr::<A>(id, runtime_ctx, on_activation)
    }

    pub async fn wait_for_finish(&self) {
        self.finish_notification.wait().await;
    }

    pub fn notify_finish(&self) {
        self.finish_notification.notify();
    }

    pub fn increment_sent_count(&self) {
        self.sent_messages.fetch_add(1, Ordering::SeqCst);
    }

    pub fn sent_count(&self) -> usize {
        self.sent_messages.load(Ordering::SeqCst)
    }

    pub fn processed_count(&self) -> usize {
        self.processed_messages.load(Ordering::SeqCst)
    }

    pub fn increment_processed_count(&self) {
        self.processed_messages.fetch_add(1, Ordering::SeqCst);
    }
}
