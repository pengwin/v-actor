use std::sync::Arc;

use crate::{
    actor::{
        Actor, ActorEnvelope, ActorFactory, ActorId, ActorParameters, ActorRunnerParameters,
        ActorVirtualRef,
    },
    actor_task::{
        spawn_context::{ActorSpawnContext, SpawnContextFactory},
        task_impl::ActorTask,
    },
    context::{ActorContext, ActorRef, ActorWithContext, RequestContext},
    message::HandleBy,
    placement::ActorPlacementStrategy,
    runtime::RuntimeRef,
    virtual_actor::ActorName,
};

/// Alias for [`ActorVirtualRef`] of the actor created by the factory
type FactoryA<F> = ActorVirtualRef<<F as ActorFactory>::Actor>;

/// Builds the spawn context of an instance from the runner parameters of its factory.
pub struct SpawnContextBuilder<F>
where
    F: ActorFactory,
    ActorEnvelope<F::Actor>: HandleBy<F::Actor>,
{
    parameters: ActorRunnerParameters<F>,
}

impl<F> SpawnContextBuilder<F>
where
    F: ActorFactory,
    ActorEnvelope<F::Actor>: HandleBy<F::Actor>,
{
    /// A builder that runs instances with `parameters`.
    pub fn new(parameters: ActorRunnerParameters<F>) -> Self {
        Self { parameters }
    }

    /// The spawn context of the instance `id`, asked for by `request_ctx`, with its context.
    pub fn package_with_context(
        &self,
        id: &ActorId<F::Actor>,
        request_ctx: &RequestContext,
        ctx: ActorContext<FactoryA<F>>,
    ) -> ActorSpawnContext<FactoryA<F>> {
        let runner = ActorTask::<F>::new(id, self.parameters.clone(), ctx);
        ActorSpawnContext::new(request_ctx, Box::new(runner))
    }
}

impl<F> SpawnContextFactory<FactoryA<F>> for SpawnContextBuilder<F>
where
    F: ActorFactory,
    ActorEnvelope<F::Actor>: HandleBy<F::Actor>,
{
    fn create(
        &self,
        id: &ActorId<F::Actor>,
        request_ctx: &RequestContext,
        runtime_ref: &RuntimeRef,
    ) -> (ActorRef<FactoryA<F>>, ActorSpawnContext<FactoryA<F>>) {
        let ctx = F::Actor::new_ctx(id, self.parameters(), runtime_ref);
        let weak_ctx = ctx.downgrade();
        (weak_ctx, self.package_with_context(id, request_ctx, ctx))
    }

    fn parameters(&self) -> &ActorParameters {
        &self.parameters.parameters
    }

    fn placement_strategy(&self) -> Option<Arc<dyn ActorPlacementStrategy<FactoryA<F>>>> {
        self.parameters.placement_strategy.clone()
    }

    fn name(&self) -> ActorName {
        F::Actor::name()
    }
}
