use v_actor::prelude::Message;

/// Writes `sequence` of `sender` into the journal.
#[derive(Message, serde::Serialize, serde::Deserialize)]
pub struct AppendMessage {
    pub sender: u32,
    pub sequence: u64,
}

/// Returns the name of the thread the actor runs on.
#[derive(Message, serde::Serialize, serde::Deserialize)]
#[result(String)]
pub struct ThreadNameMessage;
