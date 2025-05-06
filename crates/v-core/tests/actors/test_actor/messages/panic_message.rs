use v_core::message::{Message, MessageName, name_literal};

#[derive(serde::Serialize, serde::Deserialize)]
pub struct PanicMessage {
    pub value: String,
}

impl Message for PanicMessage {
    type Result = ();

    fn name() -> MessageName {
        static MESSAGE_NAME: MessageName = name_literal!(stringify!(PanicMessage));
        MESSAGE_NAME.clone()
    }
}
