pub use v_actor::prelude::*;

#[derive(Message, serde::Serialize, serde::Deserialize)]
pub struct PanicMessage {
    pub message: String,
}

#[derive(Message, serde::Serialize, serde::Deserialize)]
pub struct IncrementMessage;

#[derive(Message, serde::Serialize, serde::Deserialize)]
#[result(u8)]
pub struct AddStateMessage {
    pub value: u8,
}

#[derive(VirtualActor)]
#[remote_message(IncrementMessage)]
#[remote_message(AddStateMessage)]
#[remote_message(PanicMessage)]
#[id(String)]
pub struct TestVirtualActor;
