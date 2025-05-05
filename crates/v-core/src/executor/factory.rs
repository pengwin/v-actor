use v_async_runtime::AsyncRuntime;

use super::{Executor, ExecutorName};

/// Executor factory trait
pub trait ExecutorFactory<R: AsyncRuntime>: Send + Sync {
    /// Name of the executor
    fn name(&self) -> ExecutorName;
    /// Creates an executor
    fn create(&self) -> Box<dyn Executor<R>>;
}

/// Boxed executor factory
pub type BoxedExecutorFactory<R> = Box<dyn ExecutorFactory<R>>;
