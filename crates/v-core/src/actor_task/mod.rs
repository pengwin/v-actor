//! Actor task that runs an actor on an executor.

mod error;
mod handle;
mod spawn_context;
mod spawner_actor;
mod task_impl;
mod task_trait;

pub use error::ActorRunnerError;
pub use handle::{ActorTaskHandle, ActorTaskJoinHandle};
pub use spawn_context::ActorSpawnContext;
pub use spawn_context::SpawnContextBuilder;
pub use spawn_context::SpawnContextFactory;
pub use spawner_actor::ActorSpawner;
pub use spawner_actor::{SpawnActorMessage, VirtualActorSpawner, new_actor_spawner_ctx};
