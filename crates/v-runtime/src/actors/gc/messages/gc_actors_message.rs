use v_actor_derive::Message;

/// Message to garbage collect actors.
#[derive(Message)]
#[v_core]
pub struct GcActorsMessage {
    /// Start next garbage collection.
    pub start_gc: bool,
}
