use std::sync::Arc;

use v_async_runtime::AsyncRuntime;

use crate::executor::{Executor, ExecutorHandle, ExecutorJoinHandle};

pub type ExecutorFactory<R> = dyn Fn() -> Box<dyn Executor<R>> + Send + Sync;
pub type BoxExecutorFactory<R> = Box<ExecutorFactory<R>>;
pub type ExecutorTuple<R> = (ExecutorHandle<R>, ExecutorJoinHandle<R>);
pub type CellTuple<R> = <R as AsyncRuntime>::OnceCellAsync<ExecutorTuple<R>>;
pub type ArcCellTuple<R> = Arc<CellTuple<R>>;
