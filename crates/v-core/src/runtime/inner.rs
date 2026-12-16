use std::{sync::Arc, time::Duration};

use crate::{
    address::{ActorAddress, LocalActorAddress},
    context::{ActorRef, RequestContext},
    executor::{
        ExecutorName, ExecutorRef,
        registry::{ExecutorRegistry, ExecutorsRegistryError},
    },
    placement::LocalOnlyPlacementStrategy,
    registry::{ActorActivationError, VirtualActorRegistry},
    utils::{CancellationHandle, CancellationToken, TasksLocalSet, TasksLocalSetWaitResult},
    virtual_actor::VirtualActor,
};

use super::config::RuntimeConfig;
use super::weak::RuntimeRef;

/// Shutdown result
#[derive(Debug)]
pub enum RuntimeShutdownResult {
    /// Gracefully shutdown actors failed
    ActorsGracefulStopFailed(TasksLocalSetWaitResult),
    /// Gracefully shutdown executors failed
    ExecutorsGracefulStopFailed(TasksLocalSetWaitResult),
    /// Wait actors for shutdown failed
    WaitActorsShutdownFailed(TasksLocalSetWaitResult),
    /// Wait executors for shutdown failed
    WaitExecutorsShutdownFailed(TasksLocalSetWaitResult),
}

/// Runtime shutdown error
#[derive(Debug, thiserror::Error)]
#[error("Runtime shutdown failed: {results:?}")]
pub struct RuntimeShutdownError {
    /// Shutdown results
    pub results: Vec<RuntimeShutdownResult>,
}

/// Runtime handle
pub struct Inner {
    span: tracing::Span,
    config: RuntimeConfig,
    actor_registry: VirtualActorRegistry,
    executor_registry: ExecutorRegistry,
    ch: CancellationHandle,
    ct: CancellationToken,
}

impl Inner {
    #[must_use]
    pub fn new(
        span: tracing::Span,
        config: RuntimeConfig,
        actor_registry: VirtualActorRegistry,
        executor_registry: ExecutorRegistry,
    ) -> Self {
        let ch = CancellationHandle::default();
        let ct = ch.cancellation_token();
        Self {
            span,
            config,
            actor_registry,
            executor_registry,
            ch,
            ct,
        }
    }

    pub fn span(&self) -> &tracing::Span {
        &self.span
    }

    pub fn ct(&self) -> &CancellationToken {
        &self.ct
    }

    pub fn config(&self) -> &RuntimeConfig {
        &self.config
    }

    /// Removes the actor with the given id from the registry.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not found
    pub fn remove_if_stopped<A>(&self, id: &A::Id) -> Result<(), ActorActivationError>
    where
        A: VirtualActor,
    {
        self.actor_registry.remove_if_stopped::<A>(id)
    }

    pub async fn get_executor(
        &self,
        name: &ExecutorName,
        request_ctx: &RequestContext,
        runtime_ref: &RuntimeRef,
    ) -> Result<ExecutorRef, ExecutorsRegistryError> {
        self.executor_registry
            .get_executor(name, request_ctx, runtime_ref)
            .await
    }

    /// Returns a weak reference to locally activated actor for the given actor id.
    pub async fn actor_ref<A: VirtualActor>(
        &self,
        id: &A::Id,
        request_ctx: &RequestContext,
        runtime_ref: &RuntimeRef,
    ) -> Result<ActorRef<A>, ActorActivationError> {
        let reg = &self.actor_registry;
        if !reg.contains::<A>() {
            return Err(ActorActivationError::ActorNotFound(A::name()));
        }

        reg.get::<A>(id, request_ctx, runtime_ref).await
    }

    /// Returns a locally activated actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub async fn addr<A>(
        &self,
        id: &A::Id,
        runtime_ref: &RuntimeRef,
    ) -> Result<ActorAddress<A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        let placement = self
            .actor_registry
            .placement_strategy::<A>()?
            .unwrap_or_else(|| Arc::new(LocalOnlyPlacementStrategy::new(runtime_ref.clone())));
        placement.activate_actor(id).await
    }

    /// Returns a locally activated actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub fn local_addr<A>(
        &self,
        id: &A::Id,
        runtime_ref: &RuntimeRef,
    ) -> Result<LocalActorAddress<A>, ActorActivationError>
    where
        A: VirtualActor,
    {
        let actor_registry = &self.actor_registry;
        if !actor_registry.contains::<A>() {
            return Err(ActorActivationError::ActorNotFound(A::name()));
        }
        Ok(LocalActorAddress::new(id, runtime_ref))
    }

    /// Shutdown the runtime
    #[tracing::instrument(parent = &self.span, skip(self))]
    pub async fn shutdown(&self, timeout: Duration) -> Result<(), RuntimeShutdownError> {
        let mut err = Vec::new();
        let mut machine = v_verified_core::shutdown::ShutdownMachine::new();
        let mut prev_failed = false;

        loop {
            let step = machine.step(prev_failed);
            machine = step.machine;

            match step.action {
                v_verified_core::shutdown::ShutdownAction::GracefulStopActors => {
                    prev_failed = if let Err(e) = self.graceful_shutdown_actors(timeout).await {
                        err.push(RuntimeShutdownResult::ActorsGracefulStopFailed(e));
                        true
                    } else {
                        false
                    };
                }
                v_verified_core::shutdown::ShutdownAction::GracefulStopExecutors => {
                    prev_failed = if let Err(e) = self.graceful_shutdown_executors(timeout).await {
                        err.push(RuntimeShutdownResult::ExecutorsGracefulStopFailed(e));
                        true
                    } else {
                        false
                    };
                }
                v_verified_core::shutdown::ShutdownAction::CancelRuntime => {
                    self.ch.cancel();
                    prev_failed = false;
                }
                v_verified_core::shutdown::ShutdownAction::WaitActors => {
                    prev_failed = if let Err(e) = self.wait_shutdown(timeout).await {
                        err.push(RuntimeShutdownResult::WaitActorsShutdownFailed(e));
                        true
                    } else {
                        false
                    };
                }
                v_verified_core::shutdown::ShutdownAction::WaitExecutors => {
                    prev_failed = if let Err(e) = self.wait_executor_shutdown(timeout).await {
                        err.push(RuntimeShutdownResult::WaitExecutorsShutdownFailed(e));
                        true
                    } else {
                        false
                    };
                }
                v_verified_core::shutdown::ShutdownAction::Finish { .. } => {
                    return if err.is_empty() {
                        Ok(())
                    } else {
                        Err(RuntimeShutdownError { results: err })
                    };
                }
            }
        }
    }

    /// Gracefully shuts down all actors
    #[tracing::instrument(parent = &self.span, skip(self))]
    async fn graceful_shutdown_actors(
        &self,
        timeout: Duration,
    ) -> Result<(), TasksLocalSetWaitResult> {
        let mut local_set = TasksLocalSet::new(timeout);
        self.actor_registry.graceful_shutdown(&mut local_set);
        let result = local_set.wait().await;
        if result.timed_out > 0 {
            tracing::error!(
                "Unable to gracefully shutdown all actors. {}/{} tasks are timed out",
                result.timed_out,
                result.total
            );
            return Err(result);
        }
        tracing::debug!("{} actors are gracefully shutdown", result.total);
        Ok(())
    }

    #[tracing::instrument(parent = &self.span, skip(self))]
    async fn graceful_shutdown_executors(
        &self,
        timeout: Duration,
    ) -> Result<(), TasksLocalSetWaitResult> {
        let mut local_set = TasksLocalSet::new(timeout);
        self.executor_registry.graceful_shutdown(&mut local_set);
        let result = local_set.wait().await;
        if result.timed_out > 0 {
            tracing::error!(
                "Unable to gracefully shutdown all actors. {}/{} tasks are timed out",
                result.timed_out,
                result.total
            );
            return Err(result);
        }
        tracing::debug!("{} executors are gracefully shutdown", result.total);
        Ok(())
    }

    /// Wait actors for shutdown
    async fn wait_shutdown(&self, timeout: Duration) -> Result<(), TasksLocalSetWaitResult> {
        let mut local_set = TasksLocalSet::new(timeout);
        self.actor_registry.wait_shutdown(&mut local_set, timeout);
        let result = local_set.wait().await;
        if result.timed_out > 0 {
            tracing::error!(
                "Unable to gracefully shutdown all actors. {}/{} tasks are timed out",
                result.timed_out,
                result.total
            );
            return Err(result);
        }
        Ok(())
    }

    /// Wait actors for shutdown
    async fn wait_executor_shutdown(
        &self,
        timeout: Duration,
    ) -> Result<(), TasksLocalSetWaitResult> {
        let result = self.executor_registry.wait_shutdown(timeout).await;
        if result.timed_out > 0 {
            tracing::error!(
                "Unable to gracefully shutdown all executors. {}/{} tasks are timed out",
                result.timed_out,
                result.total
            );
            return Err(result);
        }
        Ok(())
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.ch.cancel();
    }
}
