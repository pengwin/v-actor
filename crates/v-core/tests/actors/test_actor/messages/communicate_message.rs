use v_core::{
    actor::ActorAddressError,
    message::{Message, MessageName},
    registry::ActorActivationError,
};

#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum CommunicateError {
    #[error("Failed to communicate with actor: {0}")]
    ActorActivation(#[from] ActorActivationError),
    #[error("Failed to communicate with actor: {0}")]
    SendError(#[from] ActorAddressError),
}

pub struct CommunicateMessage {
    pub value: u8,
}

impl Message for CommunicateMessage {
    type Result = Result<u8, CommunicateError>;

    fn name() -> MessageName {
        stringify!(CommunicateMessage)
    }
}
