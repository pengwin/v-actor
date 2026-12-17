//! Actor that counts its own instances.

mod actor;
mod factory;
mod messages;
mod probe;
mod virtual_actor;

pub use actor::ProbeActor;
pub use factory::ProbeActorFactory;
pub use messages::{InstanceNumberMessage, StopAndHoldMessage};
pub use probe::Probe;
pub use virtual_actor::ProbeVirtualActor;
