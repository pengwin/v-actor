use std::{sync::Arc, time::Duration};

use tokio::sync::Notify;

use v_actor_derive::Message;

#[derive(Message)]
#[v_core]
pub struct WaitMessage {
    pub timeout: Duration,
    pub notify: Arc<Notify>,
}

impl WaitMessage {
    pub fn new(timeout: Duration) -> Self {
        let notify = Arc::new(Notify::new());
        Self { timeout, notify }
    }
}
