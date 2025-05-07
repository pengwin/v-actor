use crate::{actor_runner::VirtualActorSpawner, context::WeakActorContext, utils::Promise};

pub type SpawnerWeakContext<R> = WeakActorContext<R, VirtualActorSpawner>;
pub type SpawnerContextPromise<R> = Promise<R, SpawnerWeakContext<R>>;
