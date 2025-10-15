//! Node actors and related components.

mod actor;
mod actor_names_collections;
mod factory;
mod messages;
mod virtual_actor;

pub use actor_names_collections::{ActorNamesCollections, RegisteredActor};
pub use factory::NodeActorFactory;
pub use messages::GetActorsMessage;
pub use virtual_actor::NodeVirtualActor;
