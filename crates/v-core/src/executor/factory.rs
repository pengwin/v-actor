use v_async_runtime::AsyncRuntime;

use super::{
    Executor, ExecutorName,
    round_robbin::{RoundRobbinExecutorFactory, RoundRobbinExecutorParams},
    single_threaded::{SingleThreadedExecutorFactory, SingleThreadedExecutorParams},
};

/// Executor factory trait
pub trait ExecutorFactory<R: AsyncRuntime>: Send + Sync {
    /// Name of the executor
    fn name(&self) -> &ExecutorName;
    /// Creates an executor
    fn create(&self) -> Box<dyn Executor<R>>;
}

/// Boxed executor factory
pub type BoxedExecutorFactory<R> = Box<dyn ExecutorFactory<R>>;

// Default factories

impl<R: AsyncRuntime> From<SingleThreadedExecutorParams> for BoxedExecutorFactory<R> {
    fn from(val: SingleThreadedExecutorParams) -> Self {
        let factory: SingleThreadedExecutorFactory = val.into();
        Box::new(factory)
    }
}

impl<R: AsyncRuntime> From<RoundRobbinExecutorParams> for BoxedExecutorFactory<R> {
    fn from(val: RoundRobbinExecutorParams) -> Self {
        let factory: RoundRobbinExecutorFactory = val.into();
        Box::new(factory)
    }
}

impl<R: AsyncRuntime> From<ExecutorName> for BoxedExecutorFactory<R> {
    fn from(val: ExecutorName) -> Self {
        let factory = SingleThreadedExecutorFactory::new(val.into());
        Box::new(factory)
    }
}

impl<R: AsyncRuntime> From<&str> for BoxedExecutorFactory<R> {
    fn from(val: &str) -> Self {
        let factory = SingleThreadedExecutorFactory::new(val.into());
        Box::new(factory)
    }
}

impl<R: AsyncRuntime> From<(&str, usize)> for BoxedExecutorFactory<R> {
    fn from(val: (&str, usize)) -> Self {
        let factory = RoundRobbinExecutorFactory::new(val.into());
        Box::new(factory)
    }
}
