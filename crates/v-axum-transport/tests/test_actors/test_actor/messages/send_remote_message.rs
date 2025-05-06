use v_core::{
    message::{Message, MessageName},
    virtual_actor::ActorAddressError,
};

#[derive(serde::Serialize, serde::Deserialize)]
pub struct SendRemoteMessage {
    pub value: u8,
}

impl Message for SendRemoteMessage {
    type Result = Result<u8, ActorAddressError>;

    fn name() -> MessageName {
        static MESSAGE_NAME: MessageName =
            MessageName(arcstr::literal!(stringify!(SendRemoteMessage)));
        MESSAGE_NAME.clone()
    }
}
