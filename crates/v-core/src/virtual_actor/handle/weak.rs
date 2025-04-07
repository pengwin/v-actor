use std::sync::Arc;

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
    inner: ArcSwapWeak<Option<Inner<R, A>>>,
}

impl<R, A> Clone for WeakActorHandle<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    fn clone(&self) -> Self {
        let guard = self.inner.load();
        let weak_clone = guard.clone();
        Self {
            inner: ArcSwapWeak::new(weak_clone),
        }
    }
}

impl<R, A> Default for WeakActorHandle<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    fn default() -> Self {
        let arc_none = Arc::new(None);
        let weak_none = Arc::downgrade(&arc_none);
        let inner = ArcSwapWeak::new(weak_none);
        Self::new(inner)
    }
}

impl<R, A> WeakActorHandle<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    /// Creates a new weak actor handle.
    pub(super) const fn new(inner: ArcSwapWeak<Option<Inner<R, A>>>) -> Self {
        Self { inner }
    }

    /// Upgrades the weak reference to a strong reference.
    pub fn upgrade(&self) -> Option<ActorHandle<R, A>> {
        let guard = self.inner.load();
        let inner = guard.upgrade()?;
        if inner.as_ref().as_ref().is_some_and(Inner::is_finished) {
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
