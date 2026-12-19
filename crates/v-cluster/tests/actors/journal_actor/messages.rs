use v_actor_derive::Message;

/// Writes `sequence` of `sender` into the journal.
#[derive(Message, serde::Serialize, serde::Deserialize)]
#[v_core]
pub struct AppendMessage {
    pub sender: u32,
    pub sequence: u64,
}

/// Returns the name of the thread the actor runs on.
#[derive(Message, serde::Serialize, serde::Deserialize)]
#[v_core]
#[result(String)]
pub struct ThreadNameMessage;
