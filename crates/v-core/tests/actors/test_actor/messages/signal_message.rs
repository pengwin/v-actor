use std::sync::Arc;

use tokio::sync::Notify;

use v_actor_derive::Message;

#[derive(Message)]
#[v_core]
pub struct SignalMessage {
    pub notify: Arc<Notify>,
}

impl SignalMessage {
    pub fn new() -> Self {
        let notify = Arc::new(Notify::new());
        Self { notify }
    }
}
