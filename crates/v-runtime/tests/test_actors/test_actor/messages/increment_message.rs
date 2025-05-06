use v_core::message::{Message, MessageName};

#[derive(serde::Serialize, serde::Deserialize)]
pub struct IncrementMessage;

impl Message for IncrementMessage {
    type Result = u8;

    fn name() -> MessageName {
        static MESSAGE_NAME: MessageName =
            MessageName(arcstr::literal!(stringify!(IncrementMessage)));
        MESSAGE_NAME.clone()
    }
}
