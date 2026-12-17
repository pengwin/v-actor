//! Spawner actor that starts actor tasks on an executor.

mod actor;
mod actor_factory;
mod envelope;
mod messages;
mod spawner_ctx;
mod types;
mod virtual_actor;

pub use actor::ActorSpawner;
/// exports
pub use messages::SpawnActorMessage;
pub use spawner_ctx::*;
pub use virtual_actor::VirtualActorSpawner;
