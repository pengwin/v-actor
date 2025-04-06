use v_core::message::{Message, MessageName};

pub struct StopMessage;

impl Message for StopMessage {
    type Result = ();

    fn name() -> MessageName {
        stringify!(StopMessage)
    }
}
