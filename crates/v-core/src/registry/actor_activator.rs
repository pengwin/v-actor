use v_async_runtime::AsyncRuntime;

use crate::{
    actor_runner::VirtualActorBundleFactory,
    context::RuntimeContext,
    executor::{ExecutorHandle, WeakExecutorHandle},
    virtual_actor::{VirtualActor, WeakActorHandle},
};

use super::{ActorActivationError, actor_registry::ActorRegistry};

pub struct ActorActivator<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    registry: ActorRegistry<R, A>,
    executor: WeakExecutorHandle<R>,
    runtime_context: RuntimeContext<R>,
    bundle_factory: Box<dyn VirtualActorBundleFactory<R, A>>,
}

impl<R, A> ActorActivator<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    pub fn new<P: VirtualActorBundleFactory<R, A>>(
        executor: &ExecutorHandle<R>,
        runtime_context: &RuntimeContext<R>,
        bundle_factory: P,
    ) -> Self {
        Self {
            executor: executor.downgrade(),
            runtime_context: runtime_context.clone(),
            bundle_factory: Box::new(bundle_factory),
            registry: ActorRegistry::new(),
        }
    }

    pub async fn get(&self, id: A::Id) -> Result<WeakActorHandle<R, A>, ActorActivationError> {
        let executor_handler_weak = self.executor.clone();
        self.registry
            .get_or_init(id, async move |id| {
                let actor_context = self.runtime_context.new_actor_ctx(A::name());
                let executor = executor_handler_weak
                    .upgrade()
                    .ok_or(ActorActivationError::ExecutorHandleDropped)?;
                let handle = executor
                    .spawn(id, &self.bundle_factory, &actor_context)
                    .await?;
                Ok(handle)
            })
            .await
    }
}
