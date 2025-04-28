use v_async_runtime::AsyncRuntime;

use super::VirtualActorBundle;
use crate::{
    actor::ActorParameters,
    context::{RuntimeContext, WeakContext},
    virtual_actor::{ActorName, VirtualActor},
};

/// Creates [`VirtualActorBundle`] for [`VirtualActor`]s.
pub trait VirtualActorBundleFactory<R: AsyncRuntime, A: VirtualActor>:
    Send + Sync + 'static
{
    /// Name of local actor created by bundler
    fn name(&self) -> ActorName;
    fn parameters(&self) -> &ActorParameters;
    /// Creates a bundle for the given actor id.
    fn create(
        &self,
        id: &A::Id,
        ctx: &RuntimeContext<R>,
    ) -> (WeakContext<R>, VirtualActorBundle<R, A>);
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
    ) -> (WeakContext<R>, VirtualActorBundle<R, A>) {
        self.as_ref().create(id, ctx)
    }

    fn name(&self) -> ActorName {
        self.as_ref().name()
    }
}
