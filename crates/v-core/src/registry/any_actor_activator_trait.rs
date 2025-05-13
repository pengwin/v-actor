use std::{any::Any, time::Duration};

use v_async_runtime::AsyncRuntime;

use crate::utils::TasksLocalSet;

/// Any actor type activator
pub trait AnyActorActivator: Any + Send + Sync {
    fn shutdown_gracefully(&self, waiters: &mut TasksLocalSet);

    fn wait_shutdown(&self, waiters: &mut TasksLocalSet, timeout: Duration);
}
