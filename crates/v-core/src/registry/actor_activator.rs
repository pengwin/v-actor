use v_async_runtime::AsyncRuntime;

use crate::{
    actor_handle::WeakActorHandle, actor_runner::VirtualActorBundleFactory,
    context::RuntimeContext, executor::ExecutorName, virtual_actor::VirtualActor,
};

use super::{ActorActivationError, actor_registry::ActorRegistry};

pub struct ActorActivator<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    registry: ActorRegistry<R, A>,
    executor_name: ExecutorName,
    bundle_factory: Box<dyn VirtualActorBundleFactory<R, A>>,
}

impl<R, A> ActorActivator<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    pub fn new<P: VirtualActorBundleFactory<R, A>>(
        executor_name: ExecutorName,
        bundle_factory: P,
    ) -> Self {
        Self {
            executor_name,
            bundle_factory: Box::new(bundle_factory),
            registry: ActorRegistry::new(),
        }
    }

    pub async fn get(
        &self,
        id: A::Id,
        runtime_ctx: &RuntimeContext<R>,
    ) -> Result<WeakActorHandle<R, A>, ActorActivationError> {
        let executor_handler_weak = runtime_ctx.get_executor(self.executor_name).await?;
        self.registry
            .get_or_init(id, async move |id| {
                let actor_ctx =
                    runtime_ctx.new_actor_ctx(A::name(), self.bundle_factory.parameters());
                let executor = executor_handler_weak
                    .upgrade()
                    .ok_or(ActorActivationError::ExecutorStopped)?;
                let handle = executor.spawn(id, &self.bundle_factory, actor_ctx).await?;
                Ok(handle)
            })
            .await
    }

    pub fn remove(&self, id: &A::Id) {
        self.registry.remove(id);
    }
}
