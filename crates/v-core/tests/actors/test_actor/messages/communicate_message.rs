use v_core::{registry::ActorActivationError, virtual_actor::ActorAddressError};

use v_actor_derive::Message;

#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum CommunicateError {
    #[error("Failed to communicate with actor: {0}")]
    ActorActivation(#[from] ActorActivationError),
    #[error("Failed to communicate with actor: {0}")]
    SendError(#[from] ActorAddressError),
}

#[derive(Message, serde::Serialize, serde::Deserialize)]
#[v_core]
#[result(Result<u8, CommunicateError>)]
pub struct CommunicateMessage {
    pub value: u8,
}
