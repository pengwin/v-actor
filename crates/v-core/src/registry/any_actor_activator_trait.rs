use std::{any::Any, time::Duration};

use crate::{prelude::ActorName, utils::TasksLocalSet};

/// Any actor type activator
pub trait AnyActorActivator: Any + Send + Sync {
    fn name(&self) -> ActorName;

    fn local_actor_name(&self) -> ActorName;

    fn shutdown_gracefully(&self, waiters: &mut TasksLocalSet);

    fn wait_shutdown(&self, waiters: &mut TasksLocalSet, timeout: Duration);
}
