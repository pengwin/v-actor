use crate::executor::{ExecutorName, name_literal};

use super::SingleThreadedExecutorFactory;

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
        static DEFAULT_NAME: ExecutorName = name_literal!("untitled_executor");
        Self {
            name: DEFAULT_NAME.clone(),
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

impl From<&str> for SingleThreadedExecutorParams {
    fn from(name: &str) -> Self {
        Self {
            name: name.into(),
            ..Default::default()
        }
    }
}

impl From<SingleThreadedExecutorParams> for SingleThreadedExecutorFactory {
    fn from(value: SingleThreadedExecutorParams) -> Self {
        Self::new(value)
    }
}
