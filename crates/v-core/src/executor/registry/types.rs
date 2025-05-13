use std::sync::Arc;

use v_async_runtime::RuntimeOnceCellAsync;

use crate::{
    DefaultRuntime,
    executor::{ExecutorHandle, ExecutorJoinHandle},
};

pub type ExecutorTuple = (ExecutorHandle, ExecutorJoinHandle);
pub type CellTuple = RuntimeOnceCellAsync<DefaultRuntime, ExecutorTuple>;
pub type ArcCellTuple = Arc<CellTuple>;
