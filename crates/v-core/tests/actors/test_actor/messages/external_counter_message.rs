use std::sync::{Arc, atomic::AtomicU8};

use v_core::message::{Message, MessageName, name_literal};

pub struct ExternalCounterMessage {
    pub counter: Arc<AtomicU8>,
}

impl Message for ExternalCounterMessage {
    type Result = ();

    fn name() -> MessageName {
        static MESSAGE_NAME: MessageName = name_literal!(stringify!(ExternalCounterMessage));
        MESSAGE_NAME.clone()
    }
}
