use v_async_runtime::LocalSetExecutor;

use crate::DefaultRuntime;

use super::AsyncRuntime;

pub type Spawner = <<DefaultRuntime as AsyncRuntime>::LocalSetExecutor as LocalSetExecutor>::Spawner;
