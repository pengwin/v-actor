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
    context::{Context, RuntimeContext, WeakContext},
    message::HandleBy,
    virtual_actor::ActorName,
};

pub struct ActorBundlerFactory<R, F>
where
    R: AsyncRuntime,
    F: ActorFactory<R>,
    ActorEnvelope<R, F::Actor>: HandleBy<R, F::Actor>,
{
    parameters: ActorRunnerParameters<R, F>,
}

impl<R, F> ActorBundlerFactory<R, F>
where
    R: AsyncRuntime,
    F: ActorFactory<R>,
    ActorEnvelope<R, F::Actor>: HandleBy<R, F::Actor>,
{
    pub const fn new(parameters: ActorRunnerParameters<R, F>) -> Self {
        Self { parameters }
    }

    pub fn package_with_context(
        &self,
        id: &ActorId<R, F::Actor>,
        ctx: Context<R>,
    ) -> VirtualActorBundle<R, ActorVirtualRef<R, F::Actor>> {
        let (rx, runner) = ActorRunner::<R, F>::new(id, self.parameters.clone(), ctx);
        VirtualActorBundle::new(rx, Box::new(runner))
    }
}

impl<R, F> VirtualActorBundleFactory<R, ActorVirtualRef<R, F::Actor>> for ActorBundlerFactory<R, F>
where
    R: AsyncRuntime,
    F: ActorFactory<R>,
    ActorEnvelope<R, F::Actor>: HandleBy<R, F::Actor>,
{
    fn create(
        &self,
        id: &ActorId<R, F::Actor>,
        ctx: &RuntimeContext<R>,
    ) -> (
        WeakContext<R>,
        VirtualActorBundle<R, ActorVirtualRef<R, F::Actor>>,
    ) {
        let ctx = ctx.new_ctx(&self.parameters.parameters);
        let weak_ctx = ctx.downgrade();
        (weak_ctx, self.package_with_context(id, ctx))
    }

    fn parameters(&self) -> &ActorParameters {
        &self.parameters.parameters
    }

    fn name(&self) -> ActorName {
        F::Actor::name()
    }
}
