use v_core::message::{Message, MessageName};

#[derive(serde::Serialize, serde::Deserialize)]
pub struct SetStateMessage {
    pub value: u8,
}

impl Message for SetStateMessage {
    type Result = ();

    fn name() -> MessageName {
        static MESSAGE_NAME: MessageName =
            MessageName(arcstr::literal!(stringify!(SetStateMessage)));
        MESSAGE_NAME.clone()
    }
}
