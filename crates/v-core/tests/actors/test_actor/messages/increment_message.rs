use v_core::message::{Message, MessageName, name_literal};

#[derive(serde::Serialize, serde::Deserialize)]
pub struct IncrementMessage;

impl Message for IncrementMessage {
    type Result = u8;

    fn name() -> MessageName {
        static MESSAGE_NAME: MessageName = name_literal!(stringify!(IncrementMessage));
        MESSAGE_NAME.clone()
    }
}
