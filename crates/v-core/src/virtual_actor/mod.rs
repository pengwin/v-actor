//! This module defines the virtual actor.
//!
//! See [`VirtualActor`] for more details.

mod actor_trait;
mod address_trait;
mod errors;
mod id_trait;
mod name_type;

pub use actor_trait::VirtualActor;
pub use address_trait::{EnvelopeSendFuture, VirtualActorAddress};
pub use errors::{ActorAddressError, ActorAddressInnerError, MessageSendError};
pub use id_trait::ActorId;
pub use name_type::ActorName;
pub use name_type::name_literal;
