//! This module contains the registry for actors.

mod errors;

mod actor_activator;
mod actor_registry;
mod any_activator;
mod any_actor_activator_trait;
mod builder;
mod on_activation;
mod virtual_actor_registry;

pub use builder::RegistryBuilder;
pub use errors::ActorActivationError;
pub use on_activation::{OnActorActivation, OnActorActivationCallback};
pub use virtual_actor_registry::{WeakVirtualActorRegistry, VirtualActorRegistry};
