use std::{any::Any, time::Duration};

use v_async_runtime::AsyncRuntime;

use crate::utils::TasksLocalSet;

/// Any actor type activator
pub trait AnyActorActivator<R: AsyncRuntime>: Any + Send + Sync {
    fn shutdown_gracefully(&self, waiters: &mut TasksLocalSet<R>);

    fn wait_shutdown(&self, waiters: &mut TasksLocalSet<R>, timeout: Duration);
}
