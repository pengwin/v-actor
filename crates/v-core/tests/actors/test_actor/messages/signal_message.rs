use std::sync::Arc;

use tokio::sync::Notify;

use v_core::message::{Message, MessageName, name_literal};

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
        static MESSAGE_NAME: MessageName = name_literal!(stringify!(SignalMessage));
        MESSAGE_NAME.clone()
    }
}
