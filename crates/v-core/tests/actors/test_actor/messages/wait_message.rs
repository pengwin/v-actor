use std::{sync::Arc, time::Duration};

use tokio::sync::Notify;

use v_core::message::{Message, MessageName};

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

impl Message for WaitMessage {
    type Result = ();

    fn name() -> MessageName {
        static MESSAGE_NAME: MessageName = MessageName(arcstr::literal!(stringify!(WaitMessage)));
        MESSAGE_NAME.clone()
    }
}
