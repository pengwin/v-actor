//! V Transport based on Axum
//!
//! This crate provides a transport layer for V using the Axum framework.

use axum::{Json, extract::State, http::StatusCode, routing::post};
use v_async_runtime::AsyncRuntime;
use v_core::{
    message::{FromMessage, Message, TransportRegistry},
    registry::ActorActivationError,
    virtual_actor::{ActorAddressError, VirtualActor, VirtualActorAddress},
};
use v_runtime::VRuntime;

/// This trait provides an extension for the [`axum::Router`] to register virtual actors.
pub trait VTransportRouterExt<R: AsyncRuntime> {
    /// Registers a virtual actor with the router.
    /// This method is used to expose the actor to the transport layer.
    /// It is a no-op if the actor is already registered.
    #[must_use]
    fn expose_actor<A: VirtualActor>(self) -> Self;
}

/// This trait provides an extension for the [`axum::Router`] to register virtual actors.
pub trait VTransportRouterStateExt<R: AsyncRuntime, S>: VTransportRouterExt<R> {
    /// Registers state for the router with the given runtime.
    fn with_runtime(self, runtime: &VRuntime<R>) -> S;
}

/// The state of the transport layer.
pub struct TransportState<R: AsyncRuntime> {
    /// The runtime used by the transport layer.
    runtime: VRuntime<R>,
}

impl<R: AsyncRuntime> Clone for TransportState<R> {
    fn clone(&self) -> Self {
        Self {
            runtime: self.runtime.clone(),
        }
    }
}

/// The message used for communication with the actor.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct ActorMessageDto<Id, M> {
    /// The id of the actor.
    pub id: Id,
    /// The payload of the message.
    pub message: M,
}

/// The error type for the actor runtime.
#[derive(serde::Serialize, serde::Deserialize, Debug, thiserror::Error)]
pub enum ActorRuntimeError {
    /// Actor activation error.
    #[error("Actor activation error {0}")]
    ActorActivationError(#[from] ActorActivationError),
    /// Actor address error.
    #[error("Actor address error {0}")]
    ActorAddressError(#[from] ActorAddressError),
}

/// The response from the actor.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct ActorResponseDto<R> {
    /// Actor response payload.
    pub payload: Result<R, ActorRuntimeError>,
}

async fn handler<R, A, M>(
    State(state): State<TransportState<R>>,
    Json(actor_message): Json<ActorMessageDto<A::Id, M>>,
) -> (StatusCode, Json<ActorResponseDto<M::Result>>)
where
    R: AsyncRuntime,
    A: VirtualActor,
    M: Message + Send + serde::Serialize + serde::de::DeserializeOwned,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    A::Envelope<R>: FromMessage<R, M>,
{
    let addr = match state.runtime.addr::<A>(&actor_message.id) {
        Ok(addr) => addr,
        Err(e) => {
            return (
                StatusCode::OK,
                Json(ActorResponseDto {
                    payload: Err(ActorRuntimeError::ActorActivationError(e)),
                }),
            );
        }
    };
    let response = addr
        .send(actor_message.message)
        .await
        .map_err(ActorRuntimeError::ActorAddressError);
    (StatusCode::OK, Json(ActorResponseDto { payload: response }))
}

impl<R: AsyncRuntime> VTransportRouterExt<R> for axum::Router<TransportState<R>> {
    fn expose_actor<A: VirtualActor>(self) -> Self {
        let registry = RouterTransportRegistry { router: self };
        A::register_remotes(registry).router
    }
}

struct RouterTransportRegistry<R: AsyncRuntime> {
    router: axum::Router<TransportState<R>>,
}

impl<R: AsyncRuntime, A: VirtualActor> TransportRegistry<R, A> for RouterTransportRegistry<R> {
    fn register<M>(self) -> Self
    where
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        <A as VirtualActor>::Envelope<R>: FromMessage<R, M>,
    {
        let router = self.router.route(
            &format!("/actors/{}/{}", A::name(), M::name()),
            post(handler::<R, A, M>),
        );

        Self { router }
    }
}

impl<R: AsyncRuntime> VTransportRouterStateExt<R, axum::Router<()>>
    for axum::Router<TransportState<R>>
{
    fn with_runtime(self, runtime: &VRuntime<R>) -> axum::Router<()> {
        let state = TransportState {
            runtime: runtime.clone(),
        };
        self.with_state(state)
    }
}
