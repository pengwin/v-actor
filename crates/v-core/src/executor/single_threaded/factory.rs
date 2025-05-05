use v_async_runtime::AsyncRuntime;

use crate::executor::{Executor, ExecutorFactory, ExecutorName};

use super::{SingleThreadedExecutor, SingleThreadedExecutorParams};

pub struct SingleThreadedExecutorFactory {
    params: SingleThreadedExecutorParams,
}

impl SingleThreadedExecutorFactory {
    /// Creates a new single-threaded executor factory
    pub fn new(params: SingleThreadedExecutorParams) -> Self {
        Self { params }
    }
}

impl<R> ExecutorFactory<R> for SingleThreadedExecutorFactory
where
    R: AsyncRuntime,
{
    fn create(&self) -> Box<dyn Executor<R>> {
        Box::new(SingleThreadedExecutor::new(&self.params))
    }

    fn name(&self) -> ExecutorName {
        self.params.name
    }
}
