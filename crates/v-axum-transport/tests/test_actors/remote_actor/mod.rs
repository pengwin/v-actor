//! Test actor that lives on a remote node.

mod actor;
mod factory;
mod messages;
mod virtual_actor;

pub use messages::*;

pub use actor::RemoteActor;
pub use factory::RemoteActorFactory;
pub use virtual_actor::RemoteVirtualActor;
