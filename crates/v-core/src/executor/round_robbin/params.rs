use crate::executor::{ExecutorName, single_threaded::SingleThreadedExecutorParams};

/// Parameters for the [`RoundRobbinExecutor`].
#[derive(Clone)]
pub struct RoundRobbinExecutorParams {
    /// The number of executors to create.
    pub count: usize,
    /// The name of the executor.
    pub name: ExecutorName,
    /// The parameters of single-threaded executors.
    pub params: SingleThreadedExecutorParams,
}

impl From<(&str, usize)> for RoundRobbinExecutorParams {
    fn from(val: (&str, usize)) -> Self {
        Self {
            count: val.1,
            name: val.0.into(),
            params: SingleThreadedExecutorParams::default(),
        }
    }
}
