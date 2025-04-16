use v_async_runtime::AsyncRuntime;

use super::VirtualActorBundle;
use crate::{
    actor::ActorParameters,
    context::{RuntimeContext, WeakActorContext},
    virtual_actor::VirtualActor,
};

/// Creates [`VirtualActorBundle`] for [`VirtualActor`]s.
pub trait VirtualActorBundleFactory<R: AsyncRuntime, A: VirtualActor>:
    Send + Sync + 'static
{
    fn parameters(&self) -> &ActorParameters;
    /// Creates a bundle for the given actor id.
    fn create(
        &self,
        id: &A::Id,
        ctx: &RuntimeContext<R>,
    ) -> (WeakActorContext<R>, VirtualActorBundle<R, A>);
}

impl<R, A> VirtualActorBundleFactory<R, A> for Box<dyn VirtualActorBundleFactory<R, A>>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    fn parameters(&self) -> &ActorParameters {
        self.as_ref().parameters()
    }
    fn create(
        &self,
        id: &A::Id,
        ctx: &RuntimeContext<R>,
    ) -> (WeakActorContext<R>, VirtualActorBundle<R, A>) {
        self.as_ref().create(id, ctx)
    }
}
