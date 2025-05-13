use std::sync::Arc;

use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{
        Actor, ActorEnvelope, ActorFactory, ActorId, ActorParameters, ActorRunnerParameters,
        ActorVirtualRef,
    },
    actor_runner::{
        bundle::{VirtualActorBundle, VirtualActorBundleFactory},
        runner_impl::ActorRunner,
    },
    context::{Context, RequestContext, RuntimeContext, WeakContext},
    message::HandleBy,
    placement::ActorPlacementStrategy,
    virtual_actor::ActorName,
};

pub struct ActorBundlerFactory< F>
where
    
    F: ActorFactory,
    ActorEnvelope< F::Actor>: HandleBy< F::Actor>,
{
    parameters: ActorRunnerParameters< F>,
}

impl< F> ActorBundlerFactory< F>
where
    
    F: ActorFactory,
    ActorEnvelope< F::Actor>: HandleBy< F::Actor>,
{
    pub fn new(parameters: ActorRunnerParameters< F>) -> Self {
        Self { parameters }
    }

    pub fn package_with_context(
        &self,
        id: &ActorId< F::Actor>,
        request_ctx: &RequestContext,
        ctx: Context,
    ) -> VirtualActorBundle< ActorVirtualRef< F::Actor>> {
        let (rx, runner) = ActorRunner::< F>::new(id, self.parameters.clone(), ctx);
        VirtualActorBundle::new(rx, request_ctx, Box::new(runner))
    }
}

impl< F> VirtualActorBundleFactory< ActorVirtualRef< F::Actor>> for ActorBundlerFactory< F>
where
    
    F: ActorFactory,
    ActorEnvelope< F::Actor>: HandleBy< F::Actor>,
{
    fn create(
        &self,
        id: &ActorId< F::Actor>,
        request_ctx: &RequestContext,
        ctx: &RuntimeContext,
    ) -> (
        WeakContext,
        VirtualActorBundle< ActorVirtualRef< F::Actor>>,
    ) {
        let ctx = ctx.new_ctx(&self.parameters.parameters);
        let weak_ctx = ctx.downgrade();
        (weak_ctx, self.package_with_context(id, request_ctx, ctx))
    }

    fn parameters(&self) -> &ActorParameters {
        &self.parameters.parameters
    }

    fn placement_strategy(
        &self,
    ) -> Option<Arc<dyn ActorPlacementStrategy< ActorVirtualRef< F::Actor>>>> {
        self.parameters.placement_strategy.clone()
    }

    fn name(&self) -> ActorName {
        F::Actor::name()
    }
}
