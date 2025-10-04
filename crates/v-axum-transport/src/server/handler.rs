use axum::{Json, extract::State, http::StatusCode};

use v_core::{
    context::{MessageContext, RequestContext},
    message::{FromMessage, Message},
    virtual_actor::{ActorAddressError, VirtualActor},
};

use super::{
    models::{ActorMessageDto, DispatchMessageResponse, SendMessageResponse},
    state::TransportState,
};

pub async fn send_message_handler<A, M>(
    State(state): State<TransportState>,
    Json(actor_message): Json<ActorMessageDto<A::Id, M>>,
) -> (StatusCode, Json<SendMessageResponse<M::Result>>)
where
    A: VirtualActor,
    M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    A::Envelope: FromMessage<M>,
{
    let request_ctx = RequestContext {
        request_cancellation_token: None,
        request_span: tracing::span::Span::current(),
    };
    let result = send::<A, M>(&state, actor_message, request_ctx).await;
    (
        StatusCode::OK,
        Json(SendMessageResponse { payload: result }),
    )
}

pub async fn dispatch_message_handler<A, M>(
    State(state): State<TransportState>,
    Json(actor_message): Json<ActorMessageDto<A::Id, M>>,
) -> (StatusCode, Json<DispatchMessageResponse>)
where
    A: VirtualActor,
    M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    A::Envelope: FromMessage<M>,
{
    let request_ctx = RequestContext {
        request_cancellation_token: None,
        request_span: tracing::span::Span::current(),
    };
    let error = dispatch::<A, M>(&state, actor_message, request_ctx)
        .await
        .err();
    (StatusCode::OK, Json(DispatchMessageResponse { error }))
}

async fn send<A, M>(
    state: &TransportState,
    actor_message: ActorMessageDto<A::Id, M>,
    request_ctx: RequestContext,
) -> Result<M::Result, ActorAddressError>
where
    A: VirtualActor,
    M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    A::Envelope: FromMessage<M>,
{
    let (id, message) = actor_message.to_tuple();
    let addr = state.addr::<A>(&id, &M::name())?;
    let msg = MessageContext {
        message,
        request_context: request_ctx,
    };
    let response = addr.send_local(msg).await?;
    Ok(response)
}

async fn dispatch<A, M>(
    state: &TransportState,
    actor_message: ActorMessageDto<A::Id, M>,
    request_ctx: RequestContext,
) -> Result<(), ActorAddressError>
where
    A: VirtualActor,
    M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    A::Envelope: FromMessage<M>,
{
    let (id, message) = actor_message.to_tuple();
    let addr = state.addr::<A>(&id, &M::name())?;
    let msg = MessageContext {
        message,
        request_context: request_ctx,
    };
    addr.dispatch_local(msg).await?;
    Ok(())
}
