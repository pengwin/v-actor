//! This module contains actor abstractions
//!
//! See [`LocalActor`] for more details.

mod actor_factory_error;
mod actor_factory_trait;
mod actor_trait;
mod actor_with_id_trait;
mod lifetime;
mod parameters;
mod types;

pub use crate::actor_task::ActorRunnerError; // re-export ActorRunnerError
pub use actor_factory_error::ActorFactoryError;
pub use actor_factory_trait::*;
pub use actor_with_id_trait::ActorWithId;
pub use lifetime::Lifetime;
pub use parameters::{ActorParameters, ActorRunnerParameters};

pub use actor_trait::Actor;
pub use types::*;
