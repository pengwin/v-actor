use crate::{actor_runner::VirtualActorSpawner, context::WeakActorContext, utils::Promise};

/// Type for the executor name
pub type ExecutorName = &'static str;

pub type SpawnerWeakContext<R> = WeakActorContext<R, VirtualActorSpawner>;
pub type SpawnerContextPromise<R> = Promise<R, SpawnerWeakContext<R>>;
