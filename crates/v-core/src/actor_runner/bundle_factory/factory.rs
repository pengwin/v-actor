use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{Actor, ActorEnvelope, ActorFactoryType, ActorId, ActorParameters, ActorVirtualRef},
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
    factory: ActorFactoryType<R, LA>,
    mailbox_size: usize,
}

impl<R, LA> ActorBundlerFactory<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    pub fn new(params: ActorParameters<R, LA>) -> Self {
        Self {
            factory: params.factory,
            mailbox_size: params.mailbox_size,
        }
    }

    fn package_inner(
        &self,
        id: ActorId<R, LA>,
        ctx: ActorContext<R>,
    ) -> VirtualActorBundle<R, ActorVirtualRef<R, LA>> {
        let (rx, runner) = ActorRunner::<R, LA>::new(id, self.mailbox_size, &self.factory, ctx);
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
}
