use v_core::message::{Message, MessageName, name_literal};

#[derive(serde::Serialize, serde::Deserialize)]
pub struct CalculateMessage {
    pub value: u8,
}

impl Message for CalculateMessage {
    type Result = u8;

    fn name() -> MessageName {
        static MESSAGE_NAME: MessageName = name_literal!(stringify!(CalculateMessage));
        MESSAGE_NAME.clone()
    }
}
