use v_actor_derive::Message;

#[derive(Message, serde::Serialize, serde::Deserialize)]
#[result(u8)]
#[v_core]
pub struct CalculateMessage {
    pub value: u8,
}
