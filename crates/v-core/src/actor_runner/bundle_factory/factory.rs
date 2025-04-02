use v_core_runtime::Runtime;

use crate::{
    actor::{Actor, ActorVirtualRef, LocalActorEnvelope, LocalActorFactoryType, LocalActorId},
    actor_runner::{
        bundle::{VirtualActorBundle, VirtualActorBundleFactory}, runner_impl::ActorRunner, ActorRunnerParameters
    },
    message::HandleBy,
};


pub struct ActorBundlerFactory<R, LA>
where
    R: Runtime,
    LA: Actor<R>,
    LocalActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    factory: LocalActorFactoryType<R, LA>,
    mailbox_size: usize,
}

impl<R, LA> ActorBundlerFactory<R, LA>
where
    R: Runtime,
    LA: Actor<R>,
    LocalActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    pub fn new(params: ActorRunnerParameters<R, LA>) -> Self {
        Self {
            factory: params.factory,
            mailbox_size: params.mailbox_size,
        }
    }

    fn package_inner(&self, id: LocalActorId<R, LA>) -> VirtualActorBundle<R, ActorVirtualRef<R, LA>> {
        let (rx, package) = ActorRunner::<R, LA>::new(id, self.mailbox_size, &self.factory);
        VirtualActorBundle::new(rx, Box::new(package))
    }
}

impl<R, LA> VirtualActorBundleFactory<R, ActorVirtualRef<R, LA>> for ActorBundlerFactory<R, LA>
where
    R: Runtime,
    LA: Actor<R>,
    LocalActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    fn create(&self, id: LocalActorId<R, LA>) -> VirtualActorBundle<R, ActorVirtualRef<R, LA>> {
        self.package_inner(id)
    }
}
