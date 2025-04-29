use super::errors::ActorRuntimeError;

/// The message used for communication with the actor.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct ActorMessageDto<Id, M> {
    /// The id of the actor.
    pub id: Id,
    /// The payload of the message.
    pub message: M,
}

/// The response from the actor.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct SendMessageResponse<R> {
    /// Actor response payload.
    pub payload: Result<R, ActorRuntimeError>,
}

/// The response from the actor.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct DispatchMessageResponse {
    /// Error on dispatch.
    pub error: Option<ActorRuntimeError>,
}
