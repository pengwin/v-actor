use crate::DefaultRuntime;

use v_async_runtime::AsyncRuntime;

pub type LocalSetExecutor = <DefaultRuntime as AsyncRuntime>::LocalSetExecutor;
pub type Spawner = <LocalSetExecutor as v_async_runtime::LocalSetExecutor>::Spawner;
