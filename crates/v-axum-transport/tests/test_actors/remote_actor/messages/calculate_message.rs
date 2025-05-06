use v_core::message::{Message, MessageName};

#[derive(serde::Serialize, serde::Deserialize)]
pub struct CalculateMessage {
    pub value: u8,
}

impl Message for CalculateMessage {
    type Result = u8;

    fn name() -> MessageName {
        static MESSAGE_NAME: MessageName =
            MessageName(arcstr::literal!(stringify!(CalculateMessage)));
        MESSAGE_NAME.clone()
    }
}
