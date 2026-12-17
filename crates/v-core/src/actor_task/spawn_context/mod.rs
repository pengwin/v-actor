//! Context and factories used to spawn an actor task.

mod context;
mod factory_impl;
mod factory_trait;

pub use context::ActorSpawnContext;
pub use factory_impl::SpawnContextBuilder;
pub use factory_trait::SpawnContextFactory;
