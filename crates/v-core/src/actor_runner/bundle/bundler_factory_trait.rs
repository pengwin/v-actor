use std::sync::Arc;

use v_async_runtime::AsyncRuntime;

use super::VirtualActorBundle;
use crate::{
    actor::ActorParameters,
    context::{RequestContext, RuntimeContext, WeakContext},
    placement::ActorPlacementStrategy,
    virtual_actor::{ActorName, VirtualActor},
};

/// Creates [`VirtualActorBundle`] for [`VirtualActor`]s.
pub trait VirtualActorBundleFactory<R: AsyncRuntime, A: VirtualActor>:
    Send + Sync + 'static
{
    /// Name of local actor created by bundler
    fn name(&self) -> ActorName;
    /// Returns the parameters of the actor.
    fn parameters(&self) -> &ActorParameters;
    /// Returns the placement strategy of the actor.
    fn placement_strategy(&self) -> Option<Arc<dyn ActorPlacementStrategy<R, A>>>;
    /// Creates a bundle for the given actor id.
    fn create(
        &self,
        id: &A::Id,
        request_ctx: &RequestContext<R>,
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
    fn placement_strategy(&self) -> Option<Arc<dyn ActorPlacementStrategy<R, A>>> {
        self.as_ref().placement_strategy()
    }
    fn create(
        &self,
        id: &A::Id,
        request_ctx: &RequestContext<R>,
        ctx: &RuntimeContext<R>,
    ) -> (WeakContext<R>, VirtualActorBundle<R, A>) {
        self.as_ref().create(id, request_ctx, ctx)
    }

    fn name(&self) -> ActorName {
        self.as_ref().name()
    }
}
