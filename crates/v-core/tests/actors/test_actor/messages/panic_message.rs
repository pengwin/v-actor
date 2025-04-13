use v_core::message::{Message, MessageName};

#[derive(serde::Serialize, serde::Deserialize)]
pub struct PanicMessage {
    pub value: String,
}

impl Message for PanicMessage {
    type Result = ();

    fn name() -> MessageName {
        stringify!(PanicMessage)
    }
}
