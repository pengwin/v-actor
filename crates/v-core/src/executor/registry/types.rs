use std::sync::Arc;

use v_async_runtime::AsyncRuntime;

use crate::{executor::{ExecutorHandle, ExecutorJoinHandle}, DefaultRuntime};

pub type ExecutorTuple = (ExecutorHandle, ExecutorJoinHandle);
pub type CellTuple = <DefaultRuntime as AsyncRuntime>::OnceCellAsync<ExecutorTuple>;
pub type ArcCellTuple = Arc<CellTuple>;
