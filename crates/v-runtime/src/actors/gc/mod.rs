//! This module contains the garbage collection (GC) actor for virtual actors.

mod actor;
mod actor_stats;
mod envelope;
mod factory;
mod garbage_collector;
mod gc_addr;
mod gc_addr_provider;
mod gc_ctx;
mod messages;
mod virtual_actor;

// Exports
pub use actor::GcActor;
pub use actor_stats::ActorStatsView;
pub use envelope::GcActorEnvelope;
pub use garbage_collector::GarbageCollectorForActor;
pub use gc_addr::GcAddr;
pub use gc_addr_provider::GcAddrProvider;
pub use gc_ctx::*;
pub use messages::{AddActorMessage, GcActorsMessage, GetStatsMessage};
pub use virtual_actor::GcVirtualActor;
