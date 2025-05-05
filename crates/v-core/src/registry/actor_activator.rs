use std::{sync::Arc, time::Duration};

use v_async_runtime::AsyncRuntime;

use crate::{
    actor_handle::{ActorHandle, WeakActorHandle},
    actor_runner::VirtualActorBundleFactory,
    context::RuntimeContext,
    executor::ExecutorName,
    placement::ActorPlacementStrategy,
    utils::TasksLocalSet,
    virtual_actor::VirtualActor,
};

use super::{
    ActorActivationError, OnActorActivation, actor_registry::ActorRegistry,
    any_actor_activator_trait::AnyActorActivator,
};

pub struct ActorActivator<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    registry: ActorRegistry<R, A>,
    executor_name: ExecutorName,
    on_activation: OnActorActivation<R, A>,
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
        on_activation: OnActorActivation<R, A>,
    ) -> Self {
        Self {
            executor_name,
            bundle_factory: Box::new(bundle_factory),
            registry: ActorRegistry::new(),
            on_activation,
        }
    }

    pub async fn get(
        &self,
        id: A::Id,
        runtime_ctx: &RuntimeContext<R>,
    ) -> Result<WeakActorHandle<R, A>, ActorActivationError> {
        let executor_handler_weak = runtime_ctx.get_executor(self.executor_name).await?;
        let on_activation = self.on_activation.clone();
        self.registry
            .get_or_init(id, async move |id| {
                let executor = executor_handler_weak
                    .upgrade()
                    .ok_or(ActorActivationError::ExecutorStopped)?;
                let handle = executor
                    .spawn(&id, &self.bundle_factory, runtime_ctx)
                    .await?;
                if let (Some(on_activation), Some(ctx)) =
                    (on_activation, handle.weak_ctx().upgrade())
                {
                    on_activation
                        .call(&id, &ctx.ctx().downgrade(), runtime_ctx)
                        .await;
                }
                Ok(handle)
            })
            .await
    }

    pub fn remove_if_stopped(&self, id: &A::Id) -> Option<ActorHandle<R, A>> {
        self.registry.remove_if_stopped(id)
    }

    pub fn placement_strategy(&self) -> Option<Arc<dyn ActorPlacementStrategy<R, A>>> {
        self.bundle_factory.placement_strategy()
    }
}

impl<R, A> AnyActorActivator<R> for ActorActivator<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    fn shutdown_gracefully(&self, waiters: &mut TasksLocalSet<R>) {
        self.registry.shutdown_gracefully(waiters);
    }

    fn wait_shutdown(&self, waiters: &mut TasksLocalSet<R>, timeout: Duration) {
        self.registry.wait_shutdown(waiters, timeout);
    }
}
