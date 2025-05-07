use v_core::message::{Message, MessageName, name_literal};

#[derive(serde::Serialize, serde::Deserialize)]
pub struct GetThreadNameMessage;

impl Message for GetThreadNameMessage {
    type Result = String;

    fn name() -> MessageName {
        static MESSAGE_NAME: MessageName = name_literal!(stringify!(GetThreadNameMessage));
        MESSAGE_NAME.clone()
    }
}
