use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{Actor, ActorEnvelope, ActorFactoryType, ActorId, ActorVirtualRef},
    actor_runner::{
        ActorRunnerParameters,
        bundle::{VirtualActorBundle, VirtualActorBundleFactory},
        runner_impl::ActorRunner,
    },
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
    pub fn new(params: ActorRunnerParameters<R, LA>) -> Self {
        Self {
            factory: params.factory,
            mailbox_size: params.mailbox_size,
        }
    }

    fn package_inner(&self, id: ActorId<R, LA>) -> VirtualActorBundle<R, ActorVirtualRef<R, LA>> {
        let (rx, package) = ActorRunner::<R, LA>::new(id, self.mailbox_size, &self.factory);
        VirtualActorBundle::new(rx, Box::new(package))
    }
}

impl<R, LA> VirtualActorBundleFactory<R, ActorVirtualRef<R, LA>> for ActorBundlerFactory<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    fn create(&self, id: ActorId<R, LA>) -> VirtualActorBundle<R, ActorVirtualRef<R, LA>> {
        self.package_inner(id)
    }
}
