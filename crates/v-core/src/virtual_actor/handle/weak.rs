use arc_swap::ArcSwapWeak;
use v_async_runtime::AsyncRuntime;

use crate::virtual_actor::VirtualActor;

use super::{ActorHandle, inner::Inner};

/// Weak reference to an actor handle.
pub struct WeakActorHandle<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    inner: ArcSwapWeak<Inner<R, A>>,
}

impl<R, A> Clone for WeakActorHandle<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    fn clone(&self) -> Self {
        let guard = self.inner.load();
        let weak = &*guard;
        let weak_clone = weak.clone();
        Self {
            inner: ArcSwapWeak::new(weak_clone),
        }
    }
}

impl<R, A> WeakActorHandle<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    /// Creates a new weak actor handle.
    pub(super) const fn new(inner: ArcSwapWeak<Inner<R, A>>) -> Self {
        Self { inner }
    }

    /// Upgrades the weak reference to a strong reference.
    pub fn upgrade(&self) -> Option<ActorHandle<R, A>> {
        let guard = self.inner.load();
        let inner = guard.upgrade()?;
        if inner.is_finished() {
            return None;
        }
        Some(ActorHandle { inner })
    }

    /// Swaps the weak reference with a new one and returns the old one.
    #[must_use]
    pub fn swap(&self, new_weak: Self) -> Self {
        let weak = new_weak.inner.into_inner();
        let old_inner = self.inner.swap(weak);
        Self {
            inner: ArcSwapWeak::new(old_inner),
        }
    }
}
