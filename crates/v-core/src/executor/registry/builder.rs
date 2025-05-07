use std::collections::HashMap;

use v_async_runtime::AsyncRuntime;

use super::ExecutorRegistry;
use crate::executor::{BoxedExecutorFactory, ExecutorName};

/// Builder for the [`ExecutorsRegistry`]
pub struct ExecutorRegistryBuilder<R: AsyncRuntime> {
    executor_factories: HashMap<ExecutorName, BoxedExecutorFactory<R>>,
}

impl<R: AsyncRuntime> Default for ExecutorRegistryBuilder<R> {
    fn default() -> Self {
        Self {
            executor_factories: HashMap::default(),
        }
    }
}

impl<R: AsyncRuntime> ExecutorRegistryBuilder<R> {
    /// Registers an executor with the given name
    ///
    /// # Panics
    ///
    /// Panics if an executor with the same name is already registered
    #[must_use]
    pub fn register<F>(mut self, executor_factory: F) -> Self
    where
        F: Into<BoxedExecutorFactory<R>>,
    {
        let factory = executor_factory.into();
        let executor_name = factory.name();
        assert!(
            !self.executor_factories.contains_key(executor_name),
            "Executor with name `{executor_name}` already registered"
        );
        self.executor_factories
            .insert(executor_name.clone(), factory);

        self
    }

    /// Builds the executor registry
    #[must_use]
    pub fn build(self) -> ExecutorRegistry<R> {
        ExecutorRegistry::new(self.executor_factories)
    }
}
