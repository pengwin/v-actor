//! Actor that writes into the journal actor through its directory, for causal chains.

mod actor;
mod messages;
mod virtual_actor;

pub use actor::ForwarderActorFactory;
pub use messages::ForwardMessage;
pub use virtual_actor::ForwarderVirtualActor;
