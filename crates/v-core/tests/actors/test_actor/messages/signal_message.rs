use std::sync::Arc;

use tokio::sync::Notify;

use v_core::message::{Message, MessageName};

pub struct SignalMessage {
    pub notify: Arc<Notify>,
}

impl SignalMessage {
    pub fn new() -> Self {
        let notify = Arc::new(Notify::new());
        Self { notify }
    }
}

impl Message for SignalMessage {
    type Result = ();

    fn name() -> MessageName {
        stringify!(SignalMessage)
    }
}
