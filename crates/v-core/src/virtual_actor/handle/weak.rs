use arc_swap::ArcSwapWeak;
use v_core_runtime::Runtime;

use crate::virtual_actor::VirtualActor;

use super::{ActorHandle, inner::Inner};

/// Weak reference to an actor handle.
pub struct WeakActorHandle<R, A>
where
    R: Runtime,
    A: VirtualActor,
{
    inner: ArcSwapWeak<Inner<R, A>>,
}

impl<R, A> Clone for WeakActorHandle<R, A>
where
    R: Runtime,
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
    R: Runtime,
    A: VirtualActor,
{
    /// Creates a new weak actor handle.
    pub(super) const fn new(inner: ArcSwapWeak<Inner<R, A>>) -> Self {
        Self { inner }
    }

    /// Upgrades the weak reference to a strong reference.
    pub fn upgrade(&self) -> Option<ActorHandle<R, A>> {
        let guard = self.inner.load();
        let weak = &*guard;
        let inner = weak.upgrade()?;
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
