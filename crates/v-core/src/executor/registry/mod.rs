mod builder;
mod error;
mod types;

use std::{collections::HashMap, sync::Arc, time::Duration};

use scc::HashMap as SccHashMap;
use types::{ArcCellTuple, ExecutorTuple};
use v_async_runtime::OnceCellAsync;

use crate::{
    context::{RequestContext},
    executor::WeakExecutorHandle,
    runtime::RuntimeContext,
    utils::{TasksLocalSet, TasksLocalSetWaitResult},
};

pub use builder::ExecutorRegistryBuilder;

use super::{BoxedExecutorFactory, ExecutorName};
pub use error::ExecutorsRegistryError;

/// Registry for executors
pub struct ExecutorRegistry {
    inner: Arc<Inner>,
}

/// A weak reference to the `ExecutorRegistry`.
pub struct WeakExecutorRegistry {
    inner: std::sync::Weak<Inner>,
}

impl Default for WeakExecutorRegistry {
    fn default() -> Self {
        Self {
            inner: std::sync::Weak::new(),
        }
    }
}

impl WeakExecutorRegistry {
    /// Attempts to upgrade the [`WeakExecutorRegistry`] to a strong [`ExecutorRegistry`].
    ///
    /// Returns `None` if the inner [`ExecutorRegistry`] has been dropped.
    #[must_use]
    pub fn upgrade(&self) -> Option<ExecutorRegistry> {
        self.inner.upgrade().map(|inner| ExecutorRegistry { inner })
    }
}

impl Clone for WeakExecutorRegistry {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl ExecutorRegistry {
    /// Creates a new executor registry
    #[must_use]
    pub(super) fn new(executor_factories: HashMap<ExecutorName, BoxedExecutorFactory>) -> Self {
        Self {
            inner: Arc::new(Inner::new(executor_factories)),
        }
    }

    /// Downgrades the [`ExecutorRegistry`] to a [`WeakExecutorRegistry`].
    #[must_use]
    pub fn downgrade(&self) -> WeakExecutorRegistry {
        WeakExecutorRegistry {
            inner: Arc::downgrade(&self.inner),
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
        runtime_ctx: &RuntimeContext,
    ) -> Result<WeakExecutorHandle, ExecutorsRegistryError> {
        let cell = self
            .inner
            .executors
            .entry_sync(name.clone())
            .or_default()
            .clone();
        let name = name.clone();
        let inner = self.inner.clone();
        let runtime_ctx = runtime_ctx.clone();
        let request_ctx = request_ctx.clone();
        let tuple = cell
            .get_or_try_init(move || Self::activate(inner, name, request_ctx, runtime_ctx))
            .await?;

        Ok(tuple.0.downgrade())
    }

    /// Waits executors for shutdown
    pub async fn wait_shutdown(&self, timeout: Duration) -> TasksLocalSetWaitResult {
        self.inner.wait_shutdown(timeout).await
    }

    /// Gracefully shuts down all executors in the registry.
    pub fn graceful_shutdown(&self, waiters: &mut TasksLocalSet) {
        self.inner.graceful_shutdown(waiters);
    }

    #[tracing::instrument(
        name= "activate_executor",
        skip_all,
        fields(
            executor_name = ?name,
        )
    )]
    async fn activate(
        inner: Arc<Inner>,
        name: ExecutorName,
        request_ctx: RequestContext,
        runtime_ctx: RuntimeContext,
    ) -> Result<ExecutorTuple, ExecutorsRegistryError> {
        let Some(executor_factory) = inner.executor_factories.get(&name) else {
            return Err(ExecutorsRegistryError::ExecutorNotFound { name: name.clone() });
        };

        let executor = executor_factory.create();
        let (handle, join_handle) = executor.start(&request_ctx, &runtime_ctx).await?;

        Ok((handle, join_handle))
    }
}

struct Inner {
    executor_factories: HashMap<ExecutorName, BoxedExecutorFactory>,
    executors: SccHashMap<ExecutorName, ArcCellTuple>,
}

impl Inner {
    fn new(executor_factories: HashMap<ExecutorName, BoxedExecutorFactory>) -> Self {
        Self {
            executor_factories,
            executors: SccHashMap::new(),
        }
    }

    pub async fn wait_shutdown(&self, timeout: Duration) -> TasksLocalSetWaitResult {
        let mut waiters = TasksLocalSet::new(timeout);
        let Some(mut next_entry) = self.executors.begin_async().await else {
            return waiters.wait().await;
        };

        while let Some(entry) = next_entry.next_async().await {
            let cell_clone = entry.clone();
            waiters.add_fut(async move {
                let Some(handle) = cell_clone.get() else {
                    return true;
                };

                handle.0.wait_for_finish(timeout).await
            });
            next_entry = entry;
        }
        waiters.wait().await
    }

    /// Gracefully shuts down all executors in the registry.
    pub fn graceful_shutdown(&self, waiters: &mut TasksLocalSet) {
        let Some(mut next_entry) = self.executors.begin_sync() else {
            return;
        };
        add_cell_to_waiters(next_entry.clone(), waiters);
        while let Some(entry) = next_entry.next_sync() {
            add_cell_to_waiters(entry.clone(), waiters);
            next_entry = entry;
        }
    }
}

fn add_cell_to_waiters(cell: ArcCellTuple, waiters: &mut TasksLocalSet) {
    let fut = async move {
        if let Some((handle, _)) = cell.get() {
            handle.shutdown_gracefully(true).await;
        }
        true
    };
    waiters.add_fut(fut);
}
