use std::sync::{Arc, atomic::AtomicU8};

use v_core::message::{Message, MessageName};

pub struct ExternalCounterMessage {
    pub counter: Arc<AtomicU8>,
}

impl Message for ExternalCounterMessage {
    type Result = ();

    fn name() -> MessageName {
        static MESSAGE_NAME: MessageName =
            MessageName(arcstr::literal!(stringify!(ExternalCounterMessage)));
        MESSAGE_NAME.clone()
    }
}
