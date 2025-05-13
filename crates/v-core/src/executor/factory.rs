use v_async_runtime::AsyncRuntime;

use super::{
    Executor, ExecutorName,
    round_robbin::{RoundRobbinExecutorFactory, RoundRobbinExecutorParams},
    single_threaded::{SingleThreadedExecutorFactory, SingleThreadedExecutorParams},
};

/// Executor factory trait
pub trait ExecutorFactory: Send + Sync {
    /// Name of the executor
    fn name(&self) -> &ExecutorName;
    /// Creates an executor
    fn create(&self) -> Box<dyn Executor>;
}

/// Boxed executor factory
pub type BoxedExecutorFactory = Box<dyn ExecutorFactory>;

// Default factories

impl From<SingleThreadedExecutorParams> for BoxedExecutorFactory {
    fn from(val: SingleThreadedExecutorParams) -> Self {
        let factory: SingleThreadedExecutorFactory = val.into();
        Box::new(factory)
    }
}

impl From<RoundRobbinExecutorParams> for BoxedExecutorFactory {
    fn from(val: RoundRobbinExecutorParams) -> Self {
        let factory: RoundRobbinExecutorFactory = val.into();
        Box::new(factory)
    }
}

impl From<ExecutorName> for BoxedExecutorFactory {
    fn from(val: ExecutorName) -> Self {
        let factory = SingleThreadedExecutorFactory::new(val.into());
        Box::new(factory)
    }
}

impl From<&str> for BoxedExecutorFactory {
    fn from(val: &str) -> Self {
        let factory = SingleThreadedExecutorFactory::new(val.into());
        Box::new(factory)
    }
}

impl From<(&str, usize)> for BoxedExecutorFactory {
    fn from(val: (&str, usize)) -> Self {
        let factory = RoundRobbinExecutorFactory::new(val.into());
        Box::new(factory)
    }
}
