use std::{any::Any, time::Duration};

use v_async_runtime::AsyncRuntime;

use crate::{
    utils::TasksLocalSet,
    virtual_actor::{ActorName, VirtualActor},
};

use super::{actor_activator::ActorActivator, any_actor_activator_trait::AnyActorActivator};

pub struct AnyActivator<R: AsyncRuntime> {
    pub(crate) actor_name: ActorName,
    pub(crate) inner: Box<dyn AnyActorActivator<R>>,
}

impl<R: AsyncRuntime> AnyActivator<R> {
    pub fn new<A>(activator: ActorActivator<R, A>) -> Self
    where
        R: AsyncRuntime,
        A: VirtualActor,
    {
        Self {
            actor_name: A::name(),
            inner: Box::new(activator),
        }
    }

    pub fn downcast<A>(&self) -> Option<&ActorActivator<R, A>>
    where
        R: AsyncRuntime,
        A: VirtualActor,
    {
        let inner_dyn: &dyn Any = self.inner.as_ref();
        inner_dyn.downcast_ref()
    }

    pub fn shutdown_gracefully(&self, waiters: &mut TasksLocalSet<R>) {
        self.inner.shutdown_gracefully(waiters);
    }

    pub fn wait_shutdown(&self, waiters: &mut TasksLocalSet<R>, timeout: Duration) {
        self.inner.wait_shutdown(waiters, timeout);
    }
}
