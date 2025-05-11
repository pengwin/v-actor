use axum::{Json, extract::State, http::StatusCode};
use v_async_runtime::AsyncRuntime;
use v_core::{
    context::{MessageContext, RequestContext},
    message::{FromMessage, Message},
    virtual_actor::VirtualActor,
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
    let request_ctx = RequestContext {
        request_span: tracing::info_span!("request"),
        request_cancellation_token: None,
    };
    let result = send::<R, A, M>(&state, actor_message, &request_ctx).await;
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
    let request_ctx = RequestContext {
        request_span: tracing::info_span!("request"),
        request_cancellation_token: None,
    };
    let error = dispatch::<R, A, M>(&state, actor_message, &request_ctx)
        .await
        .err();
    (StatusCode::OK, Json(DispatchMessageResponse { error }))
}

async fn send<R, A, M>(
    state: &TransportState<R>,
    actor_message: ActorMessageDto<A::Id, M>,
    request_ctx: &RequestContext<R>,
) -> Result<M::Result, ActorRuntimeError>
where
    R: AsyncRuntime,
    A: VirtualActor,
    M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    A::Envelope<R>: FromMessage<R, M>,
{
    let addr = state.addr::<A>(&actor_message.id)?;
    let msg = MessageContext {
        message: actor_message.message,
        request_context: request_ctx.clone(),
    };
    let response = addr
        .send_local(msg)
        .await
        .map_err(ActorRuntimeError::ActorAddressError)?;
    Ok(response)
}

async fn dispatch<R, A, M>(
    state: &TransportState<R>,
    actor_message: ActorMessageDto<A::Id, M>,
    request_ctx: &RequestContext<R>,
) -> Result<(), ActorRuntimeError>
where
    R: AsyncRuntime,
    A: VirtualActor,
    M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    A::Envelope<R>: FromMessage<R, M>,
{
    let addr = state.addr::<A>(&actor_message.id)?;
    let msg = MessageContext {
        message: actor_message.message,
        request_context: request_ctx.clone(),
    };
    addr.dispatch_local(msg)
        .await
        .map_err(ActorRuntimeError::ActorAddressError)?;
    Ok(())
}
