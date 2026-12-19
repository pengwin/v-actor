//! What a crate that hosts instances itself needs to spawn and reach them: the cluster host of
//! `v-cluster` keeps its own slots and starts instances on executors with these.

pub use crate::actor_task::{
    ActorSpawnContext, ActorTaskHandle, SpawnContextBuilder, SpawnContextFactory,
};
