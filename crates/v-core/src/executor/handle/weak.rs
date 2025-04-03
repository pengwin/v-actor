use v_core_runtime::Runtime;

use crate::{actor_runner::VirtualActorSpawner, virtual_actor::WeakActorHandle};

use super::ExecutorHandle;

/// Weak reference to an [`ExecutorHandle`].
pub struct WeakExecutorHandle<R: Runtime> {
    inner: WeakActorHandle<R, VirtualActorSpawner>,
}

impl<R> Clone for WeakExecutorHandle<R>
where
    R: Runtime,
{
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<R> WeakExecutorHandle<R>
where
    R: Runtime,
{
    /// Creates a new weak executor handle.
    pub const fn new(inner: WeakActorHandle<R, VirtualActorSpawner>) -> Self {
        Self { inner }
    }

    /// Upgrades the weak reference to a strong reference.
    pub fn upgrade(&self) -> Option<ExecutorHandle<R>> {
        self.inner.upgrade().map(|inner| ExecutorHandle::new(inner))
    }
}
