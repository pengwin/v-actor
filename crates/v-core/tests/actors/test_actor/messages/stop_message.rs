use v_core::message::{Message, MessageName};

#[derive(serde::Serialize, serde::Deserialize)]
pub struct StopMessage;

impl Message for StopMessage {
    type Result = ();

    fn name() -> MessageName {
        stringify!(StopMessage)
    }
}
