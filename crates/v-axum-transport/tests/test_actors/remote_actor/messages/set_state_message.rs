use v_actor_derive::Message;

#[derive(Message, serde::Serialize, serde::Deserialize)]
#[v_core]
pub struct SetStateMessage {
    pub value: u8,
}
