//! This module contains actor abstractions
//!
//! See [`LocalActor`] for more details.

mod actor_factory;
mod actor_trait;
mod actor_with_id_trait;
mod address;
mod error;
mod types;

pub use actor_factory::*;
pub use actor_with_id_trait::ActorWithId;
pub use address::ActorAddress;

pub use actor_trait::Actor;
pub use types::*;
