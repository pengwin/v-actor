use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{
        Actor, ActorEnvelope, ActorId, ActorParameters, ActorRunnerParameters, ActorVirtualRef,
    },
    actor_runner::{
        bundle::{VirtualActorBundle, VirtualActorBundleFactory},
        runner_impl::ActorRunner,
    },
    context::{Context, RuntimeContext, WeakContext},
    message::HandleBy,
    virtual_actor::ActorName,
};

pub struct ActorBundlerFactory<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    parameters: ActorRunnerParameters<R, LA>,
}

impl<R, LA> ActorBundlerFactory<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    pub const fn new(parameters: ActorRunnerParameters<R, LA>) -> Self {
        Self { parameters }
    }

    pub fn package_with_context(
        &self,
        id: &ActorId<R, LA>,
        ctx: Context<R>,
    ) -> VirtualActorBundle<R, ActorVirtualRef<R, LA>> {
        let (rx, runner) = ActorRunner::<R, LA>::new(id, self.parameters.clone(), ctx);
        VirtualActorBundle::new(rx, Box::new(runner))
    }
}

impl<R, LA> VirtualActorBundleFactory<R, ActorVirtualRef<R, LA>> for ActorBundlerFactory<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    fn create(
        &self,
        id: &ActorId<R, LA>,
        ctx: &RuntimeContext<R>,
    ) -> (
        WeakContext<R>,
        VirtualActorBundle<R, ActorVirtualRef<R, LA>>,
    ) {
        let ctx = ctx.new_ctx(&self.parameters.parameters);
        let weak_ctx = ctx.downgrade();
        (weak_ctx, self.package_with_context(id, ctx))
    }

    fn parameters(&self) -> &ActorParameters {
        &self.parameters.parameters
    }

    fn name(&self) -> ActorName {
        LA::name()
    }
}
