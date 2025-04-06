use v_core::message::{Message, MessageName};

pub struct IncrementMessage;

impl Message for IncrementMessage {
    type Result = u8;

    fn name() -> MessageName {
        stringify!(IncrementMessage)
    }
}
