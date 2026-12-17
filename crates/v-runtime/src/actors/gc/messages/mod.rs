//! Messages handled by the garbage collector actor.

mod add_actor_message;
mod gc_actors_message;
mod get_stats_message;

pub use add_actor_message::AddActorMessage;
pub use gc_actors_message::GcActorsMessage;
pub use get_stats_message::GetStatsMessage;
