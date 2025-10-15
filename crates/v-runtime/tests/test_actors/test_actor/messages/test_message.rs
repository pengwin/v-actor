use v_actor_derive::Message;

#[derive(Message, serde::Serialize, serde::Deserialize)]
#[v_core]
#[result(u8)]
pub struct TestMessage {
    pub value: u8,
}
