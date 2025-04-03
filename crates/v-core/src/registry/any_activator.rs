use std::any::Any;

use v_async_runtime::AsyncRuntime;

use crate::virtual_actor::{ActorName, VirtualActor};

use super::actor_activator::ActorActivator;

pub struct AnyActivator {
    pub(crate) actor_name: ActorName,
    pub(crate) inner: Box<dyn Any + Send + Sync>,
}

impl AnyActivator {
    pub fn new<R, A>(activator: ActorActivator<R, A>) -> Self
    where
        R: AsyncRuntime,
        A: VirtualActor,
    {
        Self {
            actor_name: A::name(),
            inner: Box::new(activator),
        }
    }

    pub fn downcast<R, A>(&self) -> Option<&ActorActivator<R, A>>
    where
        R: AsyncRuntime,
        A: VirtualActor,
    {
        self.inner.downcast_ref()
    }
}
