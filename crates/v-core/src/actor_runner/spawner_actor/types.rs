use v_core_runtime::LocalSetExecutor;

use super::Runtime;

pub type Spawner<R> = <<R as Runtime>::LocalSetExecutor as LocalSetExecutor>::Spawner;
