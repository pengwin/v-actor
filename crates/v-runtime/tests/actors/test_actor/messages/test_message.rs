use v_core::message::{Message, MessageName};

pub struct TestMessage {
    pub value: u8,
}

impl Message for TestMessage {
    type Result = u8;

    fn name() -> MessageName {
        stringify!(TestMessage)
    }
}
