use v_async_runtime::AsyncRuntime;

use crate::{actor_handle::WeakActorHandle, actor_runner::VirtualActorSpawner};

use super::ExecutorHandle;

/// Weak reference to an [`ExecutorHandle`].
pub struct WeakExecutorHandle<R: AsyncRuntime> {
    inner: WeakActorHandle<R, VirtualActorSpawner>,
}

impl<R> WeakExecutorHandle<R>
where
    R: AsyncRuntime,
{
    /// Creates a new weak executor handle.
    #[must_use]
    pub const fn new(inner: WeakActorHandle<R, VirtualActorSpawner>) -> Self {
        Self { inner }
    }

    /// Upgrades the weak reference to a strong reference.
    #[must_use]
    pub fn upgrade(&self) -> Option<ExecutorHandle<R>> {
        self.inner.upgrade().map(|inner| ExecutorHandle::new(inner))
    }
}
