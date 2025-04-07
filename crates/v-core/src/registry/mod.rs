//! This module contains the registry for actors.

mod errors;

mod actor_activator;
mod actor_registry;
mod any_activator;
mod builder;
mod virtual_actor_registry;

pub use builder::RegistryBuilder;
pub use errors::ActorActivationError;
pub use virtual_actor_registry::VirtualActorRegistry;
