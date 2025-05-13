use v_async_runtime::AsyncRuntime;

use crate::{
    address::ActorAddress, context::RuntimeContext, registry::ActorActivationError,
    utils::BoxedSendFuture, virtual_actor::VirtualActor,
};

use super::ActorPlacementStrategy;

/// Actor placement strategy that only spawns actors on the local node
pub struct LocalOnlyPlacementStrategy {
    ctx: RuntimeContext,
}

impl LocalOnlyPlacementStrategy {
    /// Creates a new [`LocalOnlyPlacementStrategy`]
    #[must_use]
    pub fn new(ctx: RuntimeContext) -> Self {
        Self { ctx }
    }
}

impl< A: VirtualActor> ActorPlacementStrategy< A>
    for LocalOnlyPlacementStrategy
{
    fn activate_actor<'a>(
        &'a self,
        id: &'a A::Id,
    ) -> BoxedSendFuture<'a, Result<ActorAddress< A>, ActorActivationError>>
    where
        Self: 'a,
    {
        Box::pin(async {
            let addr = self.ctx.local_addr::<A>(id)?;
            Ok(ActorAddress::new(addr))
        })
    }
}
