use std::sync::Arc;

use v_async_runtime::AsyncRuntime;

use crate::executor::{ExecutorHandle, ExecutorJoinHandle};

pub type ExecutorTuple<R> = (ExecutorHandle<R>, ExecutorJoinHandle<R>);
pub type CellTuple<R> = <R as AsyncRuntime>::OnceCellAsync<ExecutorTuple<R>>;
pub type ArcCellTuple<R> = Arc<CellTuple<R>>;
