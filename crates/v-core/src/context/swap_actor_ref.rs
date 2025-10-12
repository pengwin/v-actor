use std::sync::Arc;

use parking_lot::RwLock;

use crate::virtual_actor::{ActorName, VirtualActor};

use super::actor_context::ActorRef;

type Inner<A> = ActorRef<A>;
type Lock<A> = RwLock<Inner<A>>;

/// Swappable [`ActorRef`] reference.
pub struct SwapActorRef<A>
where
    A: VirtualActor,
{
    inner: Arc<Lock<A>>,
}

impl<A> Default for SwapActorRef<A>
where
    A: VirtualActor,
{
    fn default() -> Self {
        let weak_none: ActorRef<A> = ActorRef::default();
        let lock_none: Lock<A> = RwLock::new(weak_none);
        let inner = Arc::new(lock_none);
        Self { inner }
    }
}

impl<A> Clone for SwapActorRef<A>
where
    A: VirtualActor,
{
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<A> SwapActorRef<A>
where
    A: VirtualActor,
{
    /// Upgrades the weak reference to a strong reference.
    #[must_use]
    pub fn current(&self) -> Option<ActorRef<A>> {
        let inner = {
            let guard = self.inner.read();
            guard.clone()
        };
        if inner.is_terminal() {
            return None;
        }
        Some(inner)
    }

    /// Swaps the weak reference with a new one
    ///
    /// # Returns copy of new weak reference
    ///
    /// # Panics
    ///
    /// Panics if the new weak reference is not exclusive and used elsewhere.
    #[must_use]
    pub fn swap(&self, new_inner: ActorRef<A>) -> ActorRef<A> {
        let mut write_guard = self.inner.write();
        *write_guard = new_inner;
        write_guard.clone()
    }

    /// Returns the actor name for which this ref was created.
    #[must_use]
    pub fn local_actor_name(&self) -> Option<ActorName> {
        self.current().and_then(|r| r.local_actor_name())
    }

    /// Returns id of the actor for which this ref was created.
    #[must_use]
    pub fn id(&self) -> Option<A::Id> {
        self.current().and_then(|r| r.id())
    }
}
