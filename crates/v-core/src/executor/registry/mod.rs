mod builder;
mod error;
mod types;

use std::{collections::HashMap, sync::Arc, time::Duration};

use scc::HashMap as SccHashMap;
use types::{ArcCellTuple, ExecutorTuple};
use v_async_runtime::{AsyncRuntime, OnceCellAsync};

use crate::{
    context::RuntimeContext,
    executor::WeakExecutorHandle,
    utils::{TasksLocalSet, TasksLocalSetWaitResult},
};

pub use builder::ExecutorRegistryBuilder;

use super::{BoxedExecutorFactory, ExecutorName};
pub use error::ExecutorsRegistryError;

/// Registry for executors
pub struct ExecutorRegistry<R: AsyncRuntime> {
    inner: Arc<Inner<R>>,
}

impl<R: AsyncRuntime> Clone for ExecutorRegistry<R> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<R: AsyncRuntime> ExecutorRegistry<R> {
    /// Creates a new executor registry
    #[must_use]
    pub(super) fn new(executor_factories: HashMap<ExecutorName, BoxedExecutorFactory<R>>) -> Self {
        Self {
            inner: Arc::new(Inner::new(executor_factories)),
        }
    }

    /// Retrieves the executor with the given name
    ///
    /// # Errors
    ///
    /// Returns an error if the executor is not found and executor was not started successfully
    pub async fn get_executor(
        &self,
        name: ExecutorName,
        runtime_ctx: &RuntimeContext<R>,
    ) -> Result<WeakExecutorHandle<R>, ExecutorsRegistryError> {
        let cell = self
            .inner
            .executors
            .entry(name.clone())
            .or_default()
            .clone();
        let inner = self.inner.clone();
        let runtime_ctx = runtime_ctx.clone();
        let tuple = cell
            .get_or_try_init(move || Self::init(inner, name, runtime_ctx))
            .await?;

        Ok(tuple.0.downgrade())
    }

    /// Waits executors for shutdown
    pub async fn wait_shutdown(&self, timeout: Duration) -> TasksLocalSetWaitResult {
        self.inner.wait_shutdown(timeout).await
    }

    async fn init(
        inner: Arc<Inner<R>>,
        name: ExecutorName,
        runtime_ctx: RuntimeContext<R>,
    ) -> Result<ExecutorTuple<R>, ExecutorsRegistryError> {
        let Some(executor_factory) = inner.executor_factories.get(&name) else {
            return Err(ExecutorsRegistryError::ExecutorNotFound { name: name.clone() });
        };

        let executor = executor_factory.create();
        let (handle, join_handle) = executor.start(&runtime_ctx).await?;

        Ok((handle, join_handle))
    }
}

struct Inner<R: AsyncRuntime> {
    executor_factories: HashMap<ExecutorName, BoxedExecutorFactory<R>>,
    executors: SccHashMap<ExecutorName, ArcCellTuple<R>>,
}

impl<R: AsyncRuntime> Inner<R> {
    fn new(executor_factories: HashMap<ExecutorName, BoxedExecutorFactory<R>>) -> Self {
        Self {
            executor_factories,
            executors: SccHashMap::new(),
        }
    }

    pub async fn wait_shutdown(&self, timeout: Duration) -> TasksLocalSetWaitResult {
        let mut waiters = TasksLocalSet::<R>::new(timeout);
        let Some(mut next_entry) = self.executors.first_entry() else {
            return waiters.wait().await;
        };

        while let Some(entry) = next_entry.next() {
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
}
