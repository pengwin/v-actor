use std::collections::HashMap;

use super::ExecutorRegistry;
use crate::executor::{BoxedExecutorFactory, ExecutorName};

/// Builder for the [`ExecutorsRegistry`]
#[derive(Default)]
pub struct ExecutorRegistryBuilder {
    executor_factories: HashMap<ExecutorName, BoxedExecutorFactory>,
}

impl ExecutorRegistryBuilder {
    /// Registers an executor with the given name
    ///
    /// # Panics
    ///
    /// Panics if an executor with the same name is already registered
    #[must_use]
    pub fn register<F>(mut self, executor_factory: F) -> Self
    where
        F: Into<BoxedExecutorFactory>,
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
    pub fn build(self) -> ExecutorRegistry {
        ExecutorRegistry::new(self.executor_factories)
    }
}
