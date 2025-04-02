use v_core_runtime::Runtime;

use crate::{actor_runner::VirtualActorSpawner, virtual_actor::WeakActorHandle};

use super::ExecutorHandler;

pub struct WeakExecutorHandler<R: Runtime> {
    inner: WeakActorHandle<R, VirtualActorSpawner>,
}

impl<R> Clone for WeakExecutorHandler<R>
where
    R: Runtime,
{
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<R> WeakExecutorHandler<R>
where
    R: Runtime,
{
    pub const fn new(inner: WeakActorHandle<R, VirtualActorSpawner>) -> Self {
        Self { inner }
    }

    pub fn upgrade(&self) -> Option<ExecutorHandler<R>> {
        self.inner
            .upgrade()
            .map(|inner| ExecutorHandler::new(inner))
    }
}
