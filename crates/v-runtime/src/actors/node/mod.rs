//! Node actors and related components.

mod actor;
mod factory;
mod factory_builder;
mod messages;
mod virtual_actor;

pub use factory::NodeActorFactory;
pub use factory_builder::{NodeActorFactoryBuilder, RegisteredActor};
pub use messages::{DescribeSelf, NodeDescription};
pub use virtual_actor::NodeVirtualActor;
