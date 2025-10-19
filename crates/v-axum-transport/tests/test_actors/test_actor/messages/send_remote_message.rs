use v_core::virtual_actor::ActorAddressError;

use v_actor_derive::Message;

#[derive(Message, serde::Serialize, serde::Deserialize)]
#[result(Result<u8, ActorAddressError>)]
#[v_core]
pub struct SendRemoteMessage {
    pub value: u8,
}
