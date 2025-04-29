use v_core::message::{Message, MessageName};

#[derive(serde::Serialize, serde::Deserialize)]
pub struct TestMessage {
    pub value: u8,
}

impl Message for TestMessage {
    type Result = u8;

    fn name() -> MessageName {
        static MESSAGE_NAME: MessageName = MessageName(arcstr::literal!(stringify!(TestMessage)));
        MESSAGE_NAME.clone()
    }
}
