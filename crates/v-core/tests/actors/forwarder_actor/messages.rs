use v_actor_derive::Message;

/// Writes `sequence` of `sender` into journal `journal`. Replies once the journal accepted
/// it: `true`, or `false` when it could not be delivered.
#[derive(Message, serde::Serialize, serde::Deserialize)]
#[v_core]
#[result(bool)]
pub struct ForwardMessage {
    pub journal: u8,
    pub sender: u32,
    pub sequence: u64,
}
