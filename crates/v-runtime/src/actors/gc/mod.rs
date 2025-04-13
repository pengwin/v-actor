//! This module contains the garbage collection (GC) actor for virtual actors.

mod actor;
mod actor_stats;
mod envelope;
mod factory;
mod messages;
mod virtual_actor;

pub use actor::GcActor;
pub use actor_stats::ActorStatsView;
pub use factory::GcActorFactory;
pub use virtual_actor::GcVirtualActor;

pub use messages::{AddActorMessage, GetStatsMessage};
