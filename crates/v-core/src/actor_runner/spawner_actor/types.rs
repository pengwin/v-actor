use v_async_runtime::LocalSetExecutor;

use super::AsyncRuntime;

pub type Spawner<R> = <<R as AsyncRuntime>::LocalSetExecutor as LocalSetExecutor>::Spawner;
