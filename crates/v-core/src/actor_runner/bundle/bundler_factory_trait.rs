use v_core_runtime::Runtime;

use super::VirtualActorBundle;
use crate::virtual_actor::VirtualActor;

/// Creates [`VirtualActorBundle`] for [`VirtualActor`]s.
pub trait VirtualActorBundleFactory<R: Runtime, A: VirtualActor>: Send + Sync + 'static {
    /// Creates a bundle for the given actor id.
    fn create(&self, id: A::Id) -> VirtualActorBundle<R, A>;
}

impl<R, A> VirtualActorBundleFactory<R, A> for Box<dyn VirtualActorBundleFactory<R, A>>
where
    R: Runtime,
    A: VirtualActor,
{
    fn create(&self, id: A::Id) -> VirtualActorBundle<R, A> {
        self.as_ref().create(id)
    }
}
