use v_async_runtime::AsyncRuntime;

use crate::{
    address::ActorAddress, context::RuntimeContext, registry::ActorActivationError,
    utils::BoxedSendFuture, virtual_actor::VirtualActor,
};

use super::ActorPlacementStrategy;

/// Actor placement strategy that only spawns actors on the local node
pub struct LocalOnlyPlacementStrategy<R: AsyncRuntime> {
    ctx: RuntimeContext<R>,
}

impl<R: AsyncRuntime> LocalOnlyPlacementStrategy<R> {
    /// Creates a new [`LocalOnlyPlacementStrategy`]
    #[must_use]
    pub fn new(ctx: RuntimeContext<R>) -> Self {
        Self { ctx }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> ActorPlacementStrategy<R, A>
    for LocalOnlyPlacementStrategy<R>
{
    fn activate_actor<'a>(
        &'a self,
        id: &'a A::Id,
    ) -> BoxedSendFuture<'a, Result<ActorAddress<R, A>, ActorActivationError>>
    where
        Self: 'a,
    {
        Box::pin(async {
            let addr = self.ctx.local_addr::<A>(id)?;
            Ok(ActorAddress::new(addr))
        })
    }
}
