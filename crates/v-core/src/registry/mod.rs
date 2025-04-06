//! This module contains the registry for actors.

mod errors;

mod actor_activator;
mod actor_registry;
mod any_activator;
mod registry_builder;
mod virtual_actor_registry;

pub use errors::ActorActivationError;
pub use registry_builder::RegistryBuilder;
pub use virtual_actor_registry::VirtualActorRegistry;

