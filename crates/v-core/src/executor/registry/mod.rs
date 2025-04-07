mod builder;
mod error;
mod types;

use std::{collections::HashMap, sync::Arc};

use dashmap::DashMap;
use types::{ArcCellTuple, BoxExecutorFactory, ExecutorTuple};
use v_async_runtime::{AsyncRuntime, OnceCellAsync};

use crate::{context::RuntimeContext, executor::WeakExecutorHandle};

pub use builder::ExecutorRegistryBuilder;

use super::ExecutorName;
pub use error::ExecutorsRegistryError;

/// Registry for executors
pub struct ExecutorsRegistry<R: AsyncRuntime> {
    inner: Arc<Inner<R>>,
}

impl<R: AsyncRuntime> Clone for ExecutorsRegistry<R> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<R: AsyncRuntime> ExecutorsRegistry<R> {
    /// Creates a new executor registry
    #[must_use]
    pub(super) fn new(executor_factories: HashMap<ExecutorName, BoxExecutorFactory<R>>) -> Self {
        Self {
            inner: Arc::new(Inner::new(executor_factories)),
        }
    }

    /// Retrieves the executor with the given name
    ///
    /// # Errors
    ///
    /// Returns an error if the executor is not found and executor was not started successfully
    #[allow(clippy::future_not_send)]
    pub async fn get_executor(
        &self,
        name: ExecutorName,
        runtime_ctx: &RuntimeContext<R>,
    ) -> Result<WeakExecutorHandle<R>, ExecutorsRegistryError> {
        let cell = self.inner.executors.entry(name).or_default().clone();
        let inner = self.inner.clone();
        let runtime_ctx = runtime_ctx.clone();
        let tuple = cell
            .get_or_try_init(async move || Self::init(inner, name, runtime_ctx).await)
            .await?;

        Ok(tuple.0.downgrade())
    }

    #[allow(clippy::future_not_send)]
    async fn init(
        inner: Arc<Inner<R>>,
        name: ExecutorName,
        runtime_ctx: RuntimeContext<R>,
    ) -> Result<ExecutorTuple<R>, ExecutorsRegistryError> {
        let Some(executor_factory) = inner.executor_factories.get(name) else {
            return Err(ExecutorsRegistryError::ExecutorNotFound {
                name: name.to_owned(),
            });
        };

        let mut executor = executor_factory();
        let (handle, join_handle) = executor.start(&runtime_ctx).await?;

        Ok((handle, join_handle))
    }
}

struct Inner<R: AsyncRuntime> {
    executor_factories: HashMap<ExecutorName, BoxExecutorFactory<R>>,
    executors: DashMap<ExecutorName, ArcCellTuple<R>>,
}

impl<R: AsyncRuntime> Inner<R> {
    fn new(executor_factories: HashMap<ExecutorName, BoxExecutorFactory<R>>) -> Self {
        Self {
            executor_factories,
            executors: DashMap::new(),
        }
    }
}
