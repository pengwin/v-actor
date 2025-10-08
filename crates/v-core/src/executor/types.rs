use crate::{actor_task::VirtualActorSpawner, context::WeakActorContext, utils::Promise};

pub type SpawnerWeakContext = WeakActorContext<VirtualActorSpawner>;
pub type SpawnerContextPromise = Promise<SpawnerWeakContext>;
