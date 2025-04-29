use axum::{Json, extract::State, http::StatusCode};
use v_async_runtime::AsyncRuntime;
use v_core::{
    message::{FromMessage, Message},
    virtual_actor::{VirtualActor, VirtualActorAddress},
};

use super::{
    errors::ActorRuntimeError,
    models::{ActorMessageDto, DispatchMessageResponse, SendMessageResponse},
    state::TransportState,
};

pub async fn send_message_handler<R, A, M>(
    State(state): State<TransportState<R>>,
    Json(actor_message): Json<ActorMessageDto<A::Id, M>>,
) -> (StatusCode, Json<SendMessageResponse<M::Result>>)
where
    R: AsyncRuntime,
    A: VirtualActor,
    M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    A::Envelope<R>: FromMessage<R, M>,
{
    let result = send::<R, A, M>(&state, actor_message).await;
    (
        StatusCode::OK,
        Json(SendMessageResponse { payload: result }),
    )
}

pub async fn dispatch_message_handler<R, A, M>(
    State(state): State<TransportState<R>>,
    Json(actor_message): Json<ActorMessageDto<A::Id, M>>,
) -> (StatusCode, Json<DispatchMessageResponse>)
where
    R: AsyncRuntime,
    A: VirtualActor,
    M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    A::Envelope<R>: FromMessage<R, M>,
{
    let error = dispatch::<R, A, M>(&state, actor_message).await.err();
    (StatusCode::OK, Json(DispatchMessageResponse { error }))
}

async fn send<R, A, M>(
    state: &TransportState<R>,
    actor_message: ActorMessageDto<A::Id, M>,
) -> Result<M::Result, ActorRuntimeError>
where
    R: AsyncRuntime,
    A: VirtualActor,
    M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    A::Envelope<R>: FromMessage<R, M>,
{
    let addr = state.addr::<A>(&actor_message.id)?;
    let response = addr
        .send(actor_message.message)
        .await
        .map_err(ActorRuntimeError::ActorAddressError)?;
    Ok(response)
}

async fn dispatch<R, A, M>(
    state: &TransportState<R>,
    actor_message: ActorMessageDto<A::Id, M>,
) -> Result<(), ActorRuntimeError>
where
    R: AsyncRuntime,
    A: VirtualActor,
    M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    A::Envelope<R>: FromMessage<R, M>,
{
    let addr = state.addr::<A>(&actor_message.id)?;
    addr.dispatch(actor_message.message)
        .await
        .map_err(ActorRuntimeError::ActorAddressError)?;
    Ok(())
}
