use v_async_runtime::AsyncRuntime;

use crate::executor::{Executor, ExecutorFactory, ExecutorName};

use super::{RoundRobbinExecutor, RoundRobbinExecutorParams};

/// Factory to create [`RoundRobbinExecutor`].
pub struct RoundRobbinExecutorFactory {
    params: RoundRobbinExecutorParams,
}

impl RoundRobbinExecutorFactory {
    /// Creates a new [`RoundRobbinExecutorFactory`].
    #[must_use]
    pub fn new(params: RoundRobbinExecutorParams) -> Self {
        Self { params }
    }
}

impl<R> ExecutorFactory<R> for RoundRobbinExecutorFactory
where
    R: AsyncRuntime,
{
    fn create(&self) -> Box<dyn Executor<R>> {
        Box::new(RoundRobbinExecutor::new(&self.params))
    }

    fn name(&self) -> &ExecutorName {
        &self.params.name
    }
}

impl From<RoundRobbinExecutorParams> for RoundRobbinExecutorFactory {
    fn from(value: RoundRobbinExecutorParams) -> Self {
        Self::new(value)
    }
}
