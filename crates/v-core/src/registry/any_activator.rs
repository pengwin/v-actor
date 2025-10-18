use std::{any::Any, time::Duration};

use crate::{prelude::ActorName, utils::TasksLocalSet, virtual_actor::VirtualActor};

use super::{actor_activator::ActorActivator, any_actor_activator_trait::AnyActorActivator};

pub struct AnyActivator {
    inner: Box<dyn AnyActorActivator>,
}

impl AnyActivator {
    pub fn new<A>(activator: ActorActivator<A>) -> Self
    where
        A: VirtualActor,
    {
        Self {
            inner: Box::new(activator),
        }
    }

    pub fn local_actor_name(&self) -> ActorName {
        self.inner.local_actor_name()
    }

    pub fn name(&self) -> ActorName {
        self.inner.name()
    }

    pub fn downcast<A>(&self) -> Option<&ActorActivator<A>>
    where
        A: VirtualActor,
    {
        let inner_dyn: &dyn Any = self.inner.as_ref();
        inner_dyn.downcast_ref()
    }

    pub fn shutdown_gracefully(&self, waiters: &mut TasksLocalSet) {
        self.inner.shutdown_gracefully(waiters);
    }

    pub fn wait_shutdown(&self, waiters: &mut TasksLocalSet, timeout: Duration) {
        self.inner.wait_shutdown(waiters, timeout);
    }
}
