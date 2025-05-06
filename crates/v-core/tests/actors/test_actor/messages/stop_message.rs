use v_core::message::{Message, MessageName};

#[derive(serde::Serialize, serde::Deserialize)]
pub struct StopMessage;

impl Message for StopMessage {
    type Result = ();

    fn name() -> MessageName {
        static MESSAGE_NAME: MessageName = MessageName(arcstr::literal!(stringify!(StopMessage)));
        MESSAGE_NAME.clone()
    }
}
