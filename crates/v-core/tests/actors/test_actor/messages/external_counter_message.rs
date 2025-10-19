use std::sync::{Arc, atomic::AtomicU8};

use v_actor_derive::Message;

#[derive(Message)]
#[v_core]
pub struct ExternalCounterMessage {
    pub counter: Arc<AtomicU8>,
}
