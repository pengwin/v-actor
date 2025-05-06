use v_core::message::{Message, MessageName, name_literal};

#[derive(serde::Serialize, serde::Deserialize)]
pub struct StopMessage;

impl Message for StopMessage {
    type Result = ();

    fn name() -> MessageName {
        static MESSAGE_NAME: MessageName = name_literal!(stringify!(StopMessage));
        MESSAGE_NAME.clone()
    }
}
