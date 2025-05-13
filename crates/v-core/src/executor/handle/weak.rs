use v_async_runtime::AsyncRuntime;

use crate::{actor_handle::WeakActorHandle, actor_runner::VirtualActorSpawner};

use super::ExecutorHandle;

/// Weak reference to an [`ExecutorHandle`].
pub struct WeakExecutorHandle {
    inner: WeakActorHandle< VirtualActorSpawner>,
}

impl WeakExecutorHandle
where
    
{
    /// Creates a new weak executor handle.
    #[must_use]
    pub const fn new(inner: WeakActorHandle< VirtualActorSpawner>) -> Self {
        Self { inner }
    }

    /// Upgrades the weak reference to a strong reference.
    #[must_use]
    pub fn upgrade(&self) -> Option<ExecutorHandle> {
        self.inner.upgrade().map(ExecutorHandle::new)
    }
}
