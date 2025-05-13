use std::{sync::Arc, time::Duration};

use tracing::Instrument;
use v_async_runtime::AsyncRuntime;

use crate::{
    actor_handle::{ActorHandle, WeakActorHandle},
    actor_runner::VirtualActorBundleFactory,
    context::{RequestContext, RuntimeContext},
    executor::{ExecutorName, WeakExecutorHandle},
    placement::ActorPlacementStrategy,
    utils::TasksLocalSet,
    virtual_actor::VirtualActor,
};

use super::{
    ActorActivationError, OnActorActivation, actor_registry::ActorRegistry,
    any_actor_activator_trait::AnyActorActivator,
};

pub struct ActorActivator< A>
where
    
    A: VirtualActor,
{
    registry: ActorRegistry< A>,
    executor_name: ExecutorName,
    on_activation: OnActorActivation< A>,
    bundle_factory: Box<dyn VirtualActorBundleFactory< A>>,
}

impl< A> ActorActivator< A>
where
    
    A: VirtualActor,
{
    pub fn new<P: VirtualActorBundleFactory< A>>(
        executor_name: ExecutorName,
        bundle_factory: P,
        on_activation: OnActorActivation< A>,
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
        id: &A::Id,
        request_ctx: &RequestContext,
        runtime_ctx: &RuntimeContext,
    ) -> Result<WeakActorHandle< A>, ActorActivationError> {
        let executor_handler_weak = runtime_ctx
            .get_executor(&self.executor_name, request_ctx)
            .await?;
        let on_activation = self.on_activation.clone();
        self.registry
            .get_or_init(id, async move |id| {
                self.activate_actor(
                    id,
                    executor_handler_weak,
                    on_activation,
                    request_ctx,
                    runtime_ctx,
                )
                .await
            })
            .await
    }

    pub fn remove_if_stopped(&self, id: &A::Id) -> Option<ActorHandle< A>> {
        self.registry.remove_if_stopped(id)
    }

    pub fn placement_strategy(&self) -> Option<Arc<dyn ActorPlacementStrategy< A>>> {
        self.bundle_factory.placement_strategy()
    }

    #[tracing::instrument(skip(
        self,
        weak_executor_handler,
        on_activation,
        request_ctx,
        runtime_ctx
    ))]
    async fn activate_actor(
        &self,
        id: A::Id,
        weak_executor_handler: WeakExecutorHandle,
        on_activation: OnActorActivation< A>,
        request_ctx: &RequestContext,
        runtime_ctx: &RuntimeContext,
    ) -> Result<ActorHandle< A>, ActorActivationError> {
        let executor = weak_executor_handler
            .upgrade()
            .ok_or(ActorActivationError::ExecutorStopped)?;
        tracing::trace!(
            "Actor[{}] with id `{:?}` activating on `{}`",
            A::name(),
            &id,
            self.executor_name,
        );
        let handle = executor
            .spawn(&id, &self.bundle_factory, request_ctx, runtime_ctx)
            .await?;
        if let (Some(on_activation), Some(ctx)) = (on_activation, handle.weak_ctx().upgrade()) {
            on_activation
                .call(&id, &ctx.ctx().downgrade(), request_ctx, runtime_ctx)
                .instrument(
                    tracing::info_span!("on_actor_activation", virtual_actor = ?A::name(),
                        actor_id = ?id,
                        virtual_actor = ?A::name(),
                        actor = ?handle.name(),
                    ),
                )
                .await;
        }
        tracing::trace!(
            "Actor[{}] with id `{:?}` activated on executor `{}`",
            A::name(),
            &id,
            self.executor_name,
        );
        Ok(handle)
    }
}

impl< A> AnyActorActivator for ActorActivator< A>
where
    
    A: VirtualActor,
{
    fn shutdown_gracefully(&self, waiters: &mut TasksLocalSet) {
        self.registry.shutdown_gracefully(waiters);
    }

    fn wait_shutdown(&self, waiters: &mut TasksLocalSet, timeout: Duration) {
        self.registry.wait_shutdown(waiters, timeout);
    }
}
