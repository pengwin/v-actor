use super::super::{BoxedExecutorFactory, ExecutorName};
use super::ExecutorsRegistryError;
use super::types::ExecutorEntry;
use crate::{
    context::RequestContext,
    executor::ExecutorRef,
    runtime::RuntimeRef,
    utils::{Activated, SlotRegistry, TasksLocalSet, TasksLocalSetWaitResult},
};
use std::{collections::HashMap, sync::Arc, time::Duration};

type ExecutorFactories = Arc<HashMap<ExecutorName, BoxedExecutorFactory>>;

/// Registry for executors
pub struct ExecutorRegistry {
    executor_factories: ExecutorFactories,
    executors: SlotRegistry<ExecutorName, ExecutorEntry>,
}

impl ExecutorRegistry {
    /// Creates a new executor registry
    #[must_use]
    pub(crate) fn new(executor_factories: HashMap<ExecutorName, BoxedExecutorFactory>) -> Self {
        Self {
            executor_factories: Arc::new(executor_factories),
            executors: SlotRegistry::new(),
        }
    }

    /// Retrieves the executor with the given name
    ///
    /// # Errors
    ///
    /// Returns an error if the executor is not found and executor was not started successfully
    pub async fn get_executor(
        &self,
        name: &ExecutorName,
        request_ctx: &RequestContext,
        runtime_ref: &RuntimeRef,
    ) -> Result<ExecutorRef, ExecutorsRegistryError> {
        if !self.executor_factories.contains_key(name) {
            return Err(ExecutorsRegistryError::ExecutorNotFound { name: name.clone() });
        }

        let factories = self.executor_factories.clone();
        let runtime_ref = runtime_ref.clone();
        let request_ctx = request_ctx.clone();
        self.executors
            .get_or_init(
                name,
                async move |name, _| {
                    Self::activate(factories, name, request_ctx, runtime_ref)
                        .await
                        .map(Activated::Handle)
                },
                |_| ExecutorsRegistryError::ExecutorNotFound { name: name.clone() },
            )
            .await
    }

    /// Waits executors for shutdown
    pub async fn wait_shutdown(&self, timeout: Duration) -> TasksLocalSetWaitResult {
        let mut waiters = TasksLocalSet::new(timeout);
        for entry in self.executors.snapshot_active() {
            waiters.add_fut(async move { entry.handle.wait_for_finish(timeout).await });
        }
        waiters.wait().await
    }

    /// Gracefully shuts down all executors in the registry.
    pub fn graceful_shutdown(&self, waiters: &mut TasksLocalSet) {
        for entry in self.executors.snapshot_active() {
            waiters.add_fut(async move {
                entry.handle.shutdown_gracefully(true).await;
                true
            });
        }
    }

    #[tracing::instrument(
        name= "activate_executor",
        skip_all,
        fields(
            executor_name = ?name,
        )
    )]
    async fn activate(
        executor_factories: ExecutorFactories,
        name: ExecutorName,
        request_ctx: RequestContext,
        runtime_ref: RuntimeRef,
    ) -> Result<ExecutorEntry, ExecutorsRegistryError> {
        let Some(executor_factory) = executor_factories.get(&name) else {
            return Err(ExecutorsRegistryError::ExecutorNotFound { name: name.clone() });
        };

        let executor = executor_factory.create();
        let (handle, join_handle) = executor.start(&request_ctx, &runtime_ref).await?;

        Ok(ExecutorEntry {
            handle,
            _join_handle: join_handle,
        })
    }
}
