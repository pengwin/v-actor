use std::{sync::Arc, time::Duration};

use tracing::Instrument;

use crate::{
    actor_task::{ActorTaskHandle, SpawnContextFactory},
    context::{ActorRef, RequestContext},
    executor::{ExecutorName, ExecutorRef},
    placement::ActorPlacementStrategy,
    prelude::ActorName,
    runtime::RuntimeRef,
    utils::TasksLocalSet,
    virtual_actor::VirtualActor,
};

use super::{
    ActorActivationError, OnActorActivation, actor_registry::ActorRegistry,
    any_actor_activator_trait::AnyActorActivator,
};

pub struct ActorActivator<A>
where
    A: VirtualActor,
{
    local_actor_name: ActorName,
    registry: ActorRegistry<A>,
    executor_name: ExecutorName,
    on_activation: OnActorActivation<A>,
    ctx_factory: Box<dyn SpawnContextFactory<A>>,
}

impl<A> ActorActivator<A>
where
    A: VirtualActor,
{
    pub fn new<P: SpawnContextFactory<A>>(
        executor_name: ExecutorName,
        factory: P,
        on_activation: OnActorActivation<A>,
    ) -> Self {
        Self {
            local_actor_name: factory.name(),
            executor_name,
            ctx_factory: Box::new(factory),
            registry: ActorRegistry::new(),
            on_activation,
        }
    }

    pub async fn get(
        &self,
        id: &A::Id,
        request_ctx: &RequestContext,
        runtime_ref: &RuntimeRef,
    ) -> Result<ActorRef<A>, ActorActivationError> {
        let executor_handler_weak = runtime_ref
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
                    runtime_ref,
                )
                .await
            })
            .await
    }

    pub fn remove_if_stopped(&self, id: &A::Id) -> Option<ActorTaskHandle<A>> {
        self.registry.remove_if_stopped(id)
    }

    pub fn placement_strategy(&self) -> Option<Arc<dyn ActorPlacementStrategy<A>>> {
        self.ctx_factory.placement_strategy()
    }

    #[tracing::instrument(skip(self, executor_ref, on_activation, request_ctx, runtime_ref))]
    async fn activate_actor(
        &self,
        id: A::Id,
        executor_ref: ExecutorRef,
        on_activation: OnActorActivation<A>,
        request_ctx: &RequestContext,
        runtime_ref: &RuntimeRef,
    ) -> Result<ActorTaskHandle<A>, ActorActivationError> {
        tracing::trace!(
            "Actor[{}] with id `{:?}` activating on `{}`",
            A::name(),
            &id,
            self.executor_name,
        );
        let handle = executor_ref
            .spawn(&id, &self.ctx_factory, request_ctx, runtime_ref)
            .await?;
        if let Some(on_activation) = on_activation {
            on_activation
                .call(&id, handle.actor_ref(), request_ctx, runtime_ref)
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

impl<A> AnyActorActivator for ActorActivator<A>
where
    A: VirtualActor,
{
    fn shutdown_gracefully(&self, waiters: &mut TasksLocalSet) {
        self.registry.shutdown_gracefully(waiters);
    }

    fn wait_shutdown(&self, waiters: &mut TasksLocalSet, timeout: Duration) {
        self.registry.wait_shutdown(waiters, timeout);
    }

    fn local_actor_name(&self) -> ActorName {
        self.local_actor_name.clone()
    }

    fn name(&self) -> ActorName {
        A::name()
    }
}
