use std::sync::Arc;

use super::ActorSpawnContext;
use crate::{
    actor::ActorParameters,
    context::{RequestContext, WeakActorContext},
    placement::ActorPlacementStrategy,
    runtime::RuntimeRef,
    virtual_actor::{ActorName, VirtualActor},
};

/// Creates [`ActorSpawnContext`] for [`VirtualActor`]s.
pub trait SpawnContextFactory<A: VirtualActor>: Send + Sync + 'static {
    /// Name of local actor created by factory.
    fn name(&self) -> ActorName;
    /// Returns the parameters of the actor.
    fn parameters(&self) -> &ActorParameters;
    /// Returns the placement strategy of the actor.
    fn placement_strategy(&self) -> Option<Arc<dyn ActorPlacementStrategy<A>>>;
    /// Creates a context for the given actor id.
    fn create(
        &self,
        id: &A::Id,
        request_ctx: &RequestContext,
        ctx: &RuntimeRef,
    ) -> (WeakActorContext<A>, ActorSpawnContext<A>);
}

impl<A> SpawnContextFactory<A> for Box<dyn SpawnContextFactory<A>>
where
    A: VirtualActor,
{
    fn parameters(&self) -> &ActorParameters {
        self.as_ref().parameters()
    }
    fn placement_strategy(&self) -> Option<Arc<dyn ActorPlacementStrategy<A>>> {
        self.as_ref().placement_strategy()
    }
    fn create(
        &self,
        id: &A::Id,
        request_ctx: &RequestContext,
        ctx: &RuntimeRef,
    ) -> (WeakActorContext<A>, ActorSpawnContext<A>) {
        self.as_ref().create(id, request_ctx, ctx)
    }

    fn name(&self) -> ActorName {
        self.as_ref().name()
    }
}
