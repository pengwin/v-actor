//! Node actors and related components.

mod actor;
mod factory;
mod messages;
mod registered_actor;
mod virtual_actor;

pub use factory::NodeActorFactory;
pub use messages::{DescribeSelf, NodeDescription};
pub use registered_actor::RegisteredActor;
pub use virtual_actor::NodeVirtualActor;
