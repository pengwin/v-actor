use std::collections::HashMap;

use v_async_runtime::AsyncRuntime;

use crate::executor::{Executor, ExecutorName, SingleThreadedExecutor};

use super::{ExecutorsRegistry, types::BoxExecutorFactory};

/// Builder for the [`ExecutorsRegistry`]
pub struct ExecutorRegistryBuilder<R: AsyncRuntime> {
    executor_factories: HashMap<ExecutorName, BoxExecutorFactory<R>>,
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
    pub fn register_single_threaded(
        self,
        name: ExecutorName,
        stack_size: Option<usize>,
        start_queue_limit: usize,
    ) -> Self {
        self.register_executor(name, move || {
            let st = SingleThreadedExecutor::new(name, stack_size, start_queue_limit);
            Box::new(st)
        })
    }

    /// Registers an executor with the given name
    ///
    /// # Panics
    ///
    /// Panics if an executor with the same name is already registered
    #[must_use]
    pub fn register_executor<F>(mut self, name: ExecutorName, executor_factory: F) -> Self
    where
        F: Fn() -> Box<dyn Executor<R>> + Send + Sync + 'static,
    {
        assert!(
            !self.executor_factories.contains_key(name),
            "Executor with name `{name}` already registered"
        );
        self.executor_factories
            .insert(name, Box::new(executor_factory));

        self
    }

    /// Builds the executor registry
    #[must_use]
    pub fn build(self) -> ExecutorsRegistry<R> {
        ExecutorsRegistry::new(self.executor_factories)
    }
}
