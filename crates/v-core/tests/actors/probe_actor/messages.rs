use v_actor_derive::Message;

/// Returns the number of the instance that answers: 1 for the first actor value created.
#[derive(Message, serde::Serialize, serde::Deserialize)]
#[v_core]
#[result(usize)]
pub struct InstanceNumberMessage;

/// Stops the actor from inside its handler, then keeps the handler running until the test
/// opens the hold gate. Meanwhile the instance is stopped but still exists.
#[derive(Message, serde::Serialize, serde::Deserialize)]
#[v_core]
pub struct StopAndHoldMessage;
