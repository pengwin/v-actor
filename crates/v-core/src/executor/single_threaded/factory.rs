use v_async_runtime::AsyncRuntime;

use crate::executor::{Executor, ExecutorFactory, ExecutorName};

use super::{SingleThreadedExecutor, SingleThreadedExecutorParams};

/// Factory for creating [`SingleThreadedExecutor`].
pub struct SingleThreadedExecutorFactory {
    params: SingleThreadedExecutorParams,
}

impl SingleThreadedExecutorFactory {
    /// Creates a new factory for [`SingleThreadedExecutor`].
    #[must_use]
    pub fn new(params: SingleThreadedExecutorParams) -> Self {
        Self { params }
    }
}

impl ExecutorFactory for SingleThreadedExecutorFactory
where
    
{
    fn create(&self) -> Box<dyn Executor> {
        Box::new(SingleThreadedExecutor::new(&self.params))
    }

    fn name(&self) -> &ExecutorName {
        &self.params.name
    }
}
