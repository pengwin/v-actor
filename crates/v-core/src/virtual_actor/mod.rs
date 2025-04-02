//! This module defines the virtual actor.
//!
//! See [`VirtualActor`] for more details.

mod actor_trait;
mod errors;
mod handle;
mod id_trait;
mod name_type;

pub use actor_trait::VirtualActor;
pub use errors::MessageSendError;
pub use handle::*;
pub use id_trait::ActorId;
pub use name_type::ActorName;
