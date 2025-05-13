use crate::{actor_runner::VirtualActorSpawner, context::WeakActorContext, utils::Promise};

pub type SpawnerWeakContext = WeakActorContext< VirtualActorSpawner>;
pub type SpawnerContextPromise = Promise< SpawnerWeakContext>;
