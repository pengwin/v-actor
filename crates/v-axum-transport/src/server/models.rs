use v_core::{
    message::{FromMessage, Message},
    virtual_actor::{ActorAddressError, VirtualActor},
};

/// The message used for communication with the actor.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct ActorMessageDto<Id, M> {
    /// The id of the actor.
    id: Id,
    /// The payload of the message.
    message: M,
}

impl<Id, Msg> ActorMessageDto<Id, Msg> {
    /// Creates a new `ActorMessageDto` with the given id and message for send.
    #[must_use]
    pub const fn new_send<A, M>(id: &A::Id, message: M) -> ActorMessageDto<&A::Id, M>
    where
        A: VirtualActor,
        M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope: FromMessage<M>,
    {
        ActorMessageDto { id, message }
    }

    /// Creates a new `ActorMessageDto` with the given id and message for dispatch.
    #[must_use]
    pub const fn new_dispatch<A, M>(id: &A::Id, message: M) -> ActorMessageDto<&A::Id, M>
    where
        A: VirtualActor,
        M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
        A::Envelope: FromMessage<M>,
    {
        ActorMessageDto { id, message }
    }

    /// Destructures the `ActorMessageDto` into its components.
    pub fn to_tuple(self) -> (Id, Msg) {
        (self.id, self.message)
    }
}

/// The response from the actor.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct SendMessageResponse<R> {
    /// Actor response payload.
    pub payload: Result<R, ActorAddressError>,
}

/// The response from the actor.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct DispatchMessageResponse {
    /// Error on dispatch.
    pub error: Option<ActorAddressError>,
}
