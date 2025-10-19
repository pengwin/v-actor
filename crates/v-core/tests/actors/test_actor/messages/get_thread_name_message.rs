use v_actor_derive::Message;

#[derive(Message, serde::Serialize, serde::Deserialize)]
#[v_core]
#[result(String)]
pub struct GetThreadNameMessage;
