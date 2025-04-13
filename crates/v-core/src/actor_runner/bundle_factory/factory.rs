use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{
        Actor, ActorEnvelope, ActorId, ActorParameters, ActorRunnerParameters, ActorVirtualRef,
    },
    actor_runner::{
        bundle::{VirtualActorBundle, VirtualActorBundleFactory},
        runner_impl::ActorRunner,
    },
    context::ActorContext,
    message::HandleBy,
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

    fn package_inner(
        &self,
        id: ActorId<R, LA>,
        ctx: ActorContext<R>,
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
        id: ActorId<R, LA>,
        ctx: ActorContext<R>,
    ) -> VirtualActorBundle<R, ActorVirtualRef<R, LA>> {
        self.package_inner(id, ctx)
    }

    fn parameters(&self) -> &ActorParameters {
        &self.parameters.parameters
    }
}
