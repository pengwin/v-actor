use v_async_runtime::AsyncRuntime;

use crate::executor::{BoxedExecutorFactory, ExecutorName};

use super::factory::SingleThreadedExecutorFactory;

/// Parameters for the [`SingleThreadedExecutor`].
#[derive(Clone)]
pub struct SingleThreadedExecutorParams {
    /// The name of the executor's thread.
    pub name: ExecutorName,
    /// The stack size of the executor's thread.
    pub stack_size: Option<usize>,
    /// The limit of the actors to start in the queue.
    pub start_queue_limit: usize,
}

impl Default for SingleThreadedExecutorParams {
    fn default() -> Self {
        Self {
            name: "default",
            stack_size: None,
            start_queue_limit: 65535,
        }
    }
}

impl From<ExecutorName> for SingleThreadedExecutorParams {
    fn from(name: ExecutorName) -> Self {
        Self {
            name,
            ..Default::default()
        }
    }
}

impl<R: AsyncRuntime> From<SingleThreadedExecutorParams> for BoxedExecutorFactory<R> {
    fn from(val: SingleThreadedExecutorParams) -> Self {
        let factory = SingleThreadedExecutorFactory::new(val);
        Box::new(factory)
    }
}

impl<R: AsyncRuntime> From<ExecutorName> for BoxedExecutorFactory<R> {
    fn from(val: ExecutorName) -> Self {
        let factory = SingleThreadedExecutorFactory::new(val.into());
        Box::new(factory)
    }
}
