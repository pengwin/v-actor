use std::time::Instant;

use chrono::DateTime;
use v_core::{context::WeakActorContext, virtual_actor::VirtualActor};

/// Struct that holds the stats of the actor.
pub struct ActorStats<A: VirtualActor> {
    /// Weak reference to the actor context.
    pub weak_ctx: WeakActorContext<A>,
    /// Number of messages sent to the actor.
    pub sent_counter: usize,
    /// Number of messages processed by the actor.
    pub processed_counter: usize,
    /// Timestamp of the last activity of the actor
    pub last_activity_timestamp: Instant,
    /// Timestamp of the last check of the actor
    pub last_check_timestamp: DateTime<chrono::Utc>,
}

/// Representation of actor starts to return
#[derive(serde::Serialize, serde::Deserialize)]
pub struct ActorStatsView {
    /// Number of messages sent to the actor.
    pub sent_counter: usize,
    /// Number of messages processed by the actor.
    pub processed_counter: usize,
    /// Timestamp of the last check of the actor
    pub last_check_timestamp: DateTime<chrono::Utc>,
}

impl<A: VirtualActor> ActorStats<A> {
    /// Returns view of the actor stats.
    pub const fn view(&self) -> ActorStatsView {
        ActorStatsView {
            sent_counter: self.sent_counter,
            processed_counter: self.processed_counter,
            last_check_timestamp: self.last_check_timestamp,
        }
    }
}
