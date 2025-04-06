use v_core::message::{Message, MessageName};

pub struct PanicMessage {
    pub value: String,
}

impl Message for PanicMessage {
    type Result = ();

    fn name() -> MessageName {
        stringify!(PanicMessage)
    }
}
