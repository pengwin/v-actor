use std::sync::{Arc, Weak};

use parking_lot::RwLock;
use v_async_runtime::AsyncRuntime;

use crate::virtual_actor::{ActorName, VirtualActor};

use super::{ActorHandle, inner::Inner};

type WeakInner<R, A> = Weak<Inner<R, A>>;
type OptionWeak<R, A> = Option<WeakInner<R, A>>;
type LockOption<R, A> = RwLock<OptionWeak<R, A>>;

/// Weak reference to an actor handle.
pub struct WeakActorHandle<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    inner: Arc<LockOption<R, A>>,
}

impl<R, A> Default for WeakActorHandle<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    fn default() -> Self {
        let weak_none: OptionWeak<R, A> = None;
        let lock_none: LockOption<R, A> = RwLock::new(weak_none);
        let inner = Arc::new(lock_none);
        Self { inner }
    }
}

impl<R, A> WeakActorHandle<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    /// Creates a new weak actor handle.
    pub(super) fn new(inner: Weak<Inner<R, A>>) -> Self {
        let weak: OptionWeak<R, A> = Some(inner);
        let lock: LockOption<R, A> = RwLock::new(weak);
        let inner = Arc::new(lock);
        Self { inner }
    }

    /// Upgrades the weak reference to a strong reference.
    #[must_use]
    pub fn upgrade(&self) -> Option<ActorHandle<R, A>> {
        let inner = {
            let guard = self.inner.read();
            guard.as_ref()?.upgrade()
        }?;
        if inner.is_finished() {
            return None;
        }
        Some(ActorHandle { inner })
    }

    /// Swaps the weak reference with a new one
    ///
    /// # Panics
    ///
    /// Panics if the new weak reference is not exclusive and used elsewhere.
    #[allow(clippy::expect_used)]
    pub fn swap(&self, new_weak: Self) {
        let new_inner = Arc::into_inner(new_weak.inner)
            .expect("Failed to unwrap new weak. It should be exclusive");
        let new_weak = new_inner.into_inner();
        let mut write_guard = self.inner.write();
        *write_guard = new_weak;
    }

    /// Returns the actor name for which this handle was created.
    #[must_use]
    pub fn name(&self) -> Option<ActorName> {
        self.upgrade()?.name()
    }
}
