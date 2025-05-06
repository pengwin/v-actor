use v_core::{
    message::{Message, MessageName},
    registry::ActorActivationError,
    virtual_actor::ActorAddressError,
};

#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum CommunicateError {
    #[error("Failed to communicate with actor: {0}")]
    ActorActivation(#[from] ActorActivationError),
    #[error("Failed to communicate with actor: {0}")]
    SendError(#[from] ActorAddressError),
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct CommunicateMessage {
    pub value: u8,
}

impl Message for CommunicateMessage {
    type Result = Result<u8, CommunicateError>;

    fn name() -> MessageName {
        static MESSAGE_NAME: MessageName =
            MessageName(arcstr::literal!(stringify!(CommunicateMessage)));
        MESSAGE_NAME.clone()
    }
}
